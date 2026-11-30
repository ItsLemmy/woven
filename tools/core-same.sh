#!/bin/bash
set -uo pipefail

strip() {
  perl -0777 -ne '
    s/\r\n/\n/g;
    s/\\\n//g;
    my $literal = qr/"(?:\\.|[^"\\\n])*"|\x27(?:\\.|[^\x27\\\n])*\x27/;
    s{($literal)|//[^\n]*|/\*.*?\*/}{defined $1 ? $1 : " "}gse;
    s{($literal)|[ \t\f]+}{defined $1 ? $1 : " "}ge;
    s{($literal)|([(\[]) | ([)\],;])}{defined $1 ? $1 : defined $2 ? $2 : $3}ge;
    s/^ +| +$//mg;
    s/\n\n+/\n/g;
    s/^\n//;
    print;
  '
}

abi() {
  local status=0 texts
  texts=$(mktemp -d) || return 2
  printf '%s\n' "$1" > "$texts/old" && printf '%s\n' "$2" > "$texts/new" || {
    rm -rf "$texts"
    return 2
  }
  perl -e '
    use strict;
    use warnings;
    my ($file, $old_path, $new_path) = @ARGV;
    sub slurp {
      my ($path) = @_;
      open my $in, "<", $path or die "$path: $!";
      local $/;
      return scalar <$in>;
    }
    sub tidy {
      my ($text) = @_;
      $text =~ s/\s+/ /g;
      $text =~ s/([(\[]) /$1/g;
      $text =~ s/ ([)\],;])/$1/g;
      $text =~ s/^ | $//g;
      return $text;
    }
    sub members {
      my ($body, $separator) = @_;
      my @members;
      my ($member, $depth) = ("", 0);
      for my $char (split //, $body) {
        $depth++ if $char eq "{";
        $depth-- if $char eq "}";
        if ($char eq $separator && $depth == 0) {
          push @members, tidy($member);
          $member = "";
        } else {
          $member .= $char;
        }
      }
      push @members, tidy($member);
      return [grep { $_ ne "" } @members];
    }
    sub item {
      my ($context, $text) = @_;
      $text = tidy($text);
      if ($text =~ /^(?:typedef )?(struct|union|enum) (\w+) \{(.*)\}(.*);$/s) {
        return {key => "$context|$1 $2", text => $text, kind => "aggregate", name => $2, tag => $1,
                members => members($3, $1 eq "enum" ? "," : ";"), tail => $4};
      }
      return {key => "$context|$text", text => $text, kind => $text =~ /^typedef\b/ ? "type" : "export"};
    }
    sub items {
      my ($source) = @_;
      my (@items, @context);
      my ($buffer, $depth) = ("", 0);
      for my $line (split /\n/, $source) {
        if ($depth == 0 && $buffer !~ /\S/ && $line =~ /^#\s*(\w+)\s*(.*)$/) {
          my ($directive, $rest) = ($1, $2);
          my $context = join " ", @context;
          if ($directive =~ /^if/) {
            push @context, $line;
          } elsif ($directive =~ /^(?:elif|else)$/) {
            $context[-1] .= " $line" if @context;
          } elsif ($directive eq "endif") {
            pop @context;
          } elsif ($directive eq "define" && $rest =~ /^(\w+)/) {
            push @items, {key => "$context|#define $1", text => $line, kind => "define"};
          } else {
            push @items, {key => "$context|$line", text => $line, kind => "directive"};
          }
          next;
        }
        for my $char (split //, "$line\n") {
          if ($char eq "}" && $depth == 0) {
            $buffer = "";
            next;
          }
          $buffer .= $char;
          if ($char eq "{") {
            $depth++;
            if ($depth == 1 && tidy($buffer) eq "extern \"C\" {") {
              ($buffer, $depth) = ("", 0);
            }
          } elsif ($char eq "}") {
            $depth--;
          } elsif ($char eq ";" && $depth == 0) {
            push @items, item(join(" ", @context), $buffer);
            $buffer = "";
          }
        }
      }
      push @items, item(join(" ", @context), $buffer) if $buffer =~ /\S/;
      return @items;
    }
    my %grows = map { $_ => 1 } qw(bc_host bc_api);
    my %new;
    push @{$new{$_->{key}}}, $_ for items(slurp($new_path));
    my @why;
    for my $old (items(slurp($old_path))) {
      my $now = $new{$old->{key}} && shift @{$new{$old->{key}}};
      if (!$now) {
        push @why, "gone or changed: $old->{text}";
        next;
      }
      next if $now->{text} eq $old->{text};
      if ($old->{kind} eq "aggregate" && $now->{tail} eq $old->{tail} &&
          ($grows{$old->{name}} || $old->{tag} eq "enum")) {
        my @before = @{$old->{members}};
        my @after = @{$now->{members}};
        next if @after >= @before && join("\0", @before) eq join("\0", @after[0 .. $#before]);
        push @why, "$old->{tag} $old->{name} changed other than at its end";
        next;
      }
      push @why, "changed: $old->{text}";
    }
    for my $left (map { @$_ } values %new) {
      next if $left->{kind} ne "export" && $left->{kind} ne "directive";
      push @why, $left->{kind} eq "export"
        ? "a new export an older engine lacks, which belongs in bc_api: $left->{text}"
        : "a new directive: $left->{text}";
    }
    exit 0 unless @why;
    for my $why ((sort @why)[0 .. ($#why < 4 ? $#why : 4)]) {
      $why = substr($why, 0, 157) . "..." if length $why > 160;
      print STDERR "core-same: $file: $why\n";
    }
    exit 1;
  ' "$3" "$texts/old" "$texts/new" || status=$?
  rm -rf "$texts"
  [ "$status" -le 1 ] || status=2
  return "$status"
}

usage() {
  echo "usage: core-same.sh [--abi] <a> <b>|- <path>..., core-same.sh --abi-files <old> <new>" \
    "or core-same.sh --strip < file" >&2
  exit 2
}

mode=same
case ${1:-} in
--strip)
  strip
  exit
  ;;
--abi-files)
  [ $# -eq 3 ] || usage
  left=$(strip < "$2") && right=$(strip < "$3") || exit 2
  abi "$left" "$right" "$3"
  exit
  ;;
--abi)
  mode=abi
  shift
  ;;
esac
[ $# -ge 3 ] || usage
cd "$(dirname "$0")/.." || exit 2
a=$1 b=$2
shift 2
if [ "$b" = - ]; then
  files=$(git diff --name-only --no-renames "$a" -- "$@") || exit 2
else
  files=$(git diff --name-only --no-renames "$a" "$b" -- "$@") || exit 2
fi
version() {
  if [ "$2" = - ]; then cat -- "$1"; else git show "$2:$1"; fi
}
same=0
while IFS= read -r file; do
  [ -n "$file" ] || continue
  case $mode:$file in
  abi:*.h)
    if left=$(version "$file" "$a" 2>/dev/null | strip) &&
      right=$(version "$file" "$b" 2>/dev/null | strip) && abi "$left" "$right" "$file"; then
      echo "core-same: $file keeps the ABI of ${a:0:12}'s, adding only to the ends of bc_host," \
        "bc_api and enums, or new constants and types" >&2
      continue
    fi
    ;;
  *:*.h | *:*.hh | *:*.hpp | *:*.c | *:*.cc | *:*.cpp | *:*.m | *:*.mm | *:*.mojom | *:*.proto)
    if left=$(version "$file" "$a" 2>/dev/null | strip) &&
      right=$(version "$file" "$b" 2>/dev/null | strip) && [ "$left" = "$right" ]; then
      echo "core-same: $file differs from ${a:0:12}'s only in comments and spacing" >&2
      continue
    fi
    ;;
  esac
  same=1
done <<EOF
$files
EOF
exit $same
