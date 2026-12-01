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
  trap 'rm -rf "$texts"; exit 2' INT TERM
  printf '%s\n' "$1" > "$texts/old" && printf '%s\n' "$2" > "$texts/new" || {
    rm -rf "$texts"
    trap - INT TERM
    return 2
  }
  perl -e '
    use strict;
    use warnings;
    my ($file, $old_path, $new_path) = @ARGV;
    my $literal = qr/"(?:\\.|[^"\\\n])*"|\x27(?:\\.|[^\x27\\\n])*\x27/;
    sub slurp {
      my ($path) = @_;
      open my $in, "<", $path or die "$path: $!";
      local $/;
      return scalar <$in>;
    }
    sub tidy {
      my ($text) = @_;
      $text =~ s{($literal)|\s*([{}])\s*}{defined $1 ? $1 : " $2 "}ge;
      $text =~ s{($literal)|\s+}{defined $1 ? $1 : " "}ge;
      $text =~ s{($literal)|([(\[]) | ([)\],;])}{defined $1 ? $1 : defined $2 ? $2 : $3}ge;
      $text =~ s/^ | $//g;
      return $text;
    }
    sub members {
      my ($body, $separator) = @_;
      my @members;
      my ($member, $depth) = ("", 0);
      for my $token ($body =~ /$literal|./gs) {
        $depth++ if $token eq "{";
        $depth-- if $token eq "}";
        if ($token eq $separator && $depth == 0) {
          push @members, tidy($member);
          $member = "";
        } else {
          $member .= $token;
        }
      }
      push @members, tidy($member);
      return [grep { $_ ne "" } @members];
    }
    sub item {
      my ($context, $text) = @_;
      $text = tidy($text);
      if ($text =~ /^(typedef )?(struct|union|enum) (\w+) (\{(?:$literal|[^{}"\x27]|(?4))*\})(.*);$/s) {
        my ($typedef, $tag, $name, $body, $tail) = ($1 // "", $2, $3, substr($4, 1, -1), $5);
        return {key => "$context|$tag $name", text => $text, name => $name, tag => $tag,
                kind => $typedef || $tail !~ /\S/ ? "aggregate" : "export", head => "$typedef$tag",
                members => members($body, $tag eq "enum" ? "," : ";"), tail => $tail};
      }
      my $kind = $text =~ /^(?:typedef\b|(?:struct|union|enum) \w+;$)/ ? "type" : "export";
      return {key => "$context|$text", text => $text, kind => $kind};
    }
    sub items {
      my ($source) = @_;
      my (@items, @context, @linkage);
      my ($buffer, $depth) = ("", 0);
      my $where = sub { join " ", @context, map { "extern \"C\" from [$_]" } @linkage };
      for my $line (split /\n/, $source) {
        if ($depth == 0 && $buffer !~ /\S/ && $line =~ /^#\s*(\w+)\s*(.*)$/) {
          my ($directive, $rest) = ($1, $2);
          my $context = $where->();
          if ($directive =~ /^if/) {
            push @context, $line;
          } elsif ($directive =~ /^(?:elif|else)$/) {
            $context[-1] .= " $line" if @context;
          } elsif ($directive eq "endif") {
            pop @context;
          } elsif ($directive eq "define" && $rest =~ /^(\w+)/) {
            push @items, {key => "$context|#define $1", text => $line, kind => "define", name => $1};
          } else {
            push @items, {key => "$context|$line", text => $line, kind => "directive"};
          }
          next;
        }
        if ($line =~ /^#/) {
          push @items, {key => $where->() . "|$buffer|$line", text => $line, kind => "directive"};
          next;
        }
        for my $token ("$line\n" =~ /$literal|./gs) {
          if ($token eq "}" && $depth == 0 && $buffer !~ /\S/) {
            push @items, {key => $where->() . "|}", text => "}", kind => "directive"} unless pop @linkage;
            $buffer = "";
            next;
          }
          $buffer .= $token;
          if ($token eq "{") {
            $depth++;
            if ($depth == 1 && tidy($buffer) eq "extern \"C\" {") {
              push @linkage, join " ", @context;
              ($buffer, $depth) = ("", 0);
            }
          } elsif ($token eq "}") {
            $depth-- if $depth > 0;
          } elsif ($token eq ";" && $depth == 0) {
            push @items, item($where->(), $buffer);
            $buffer = "";
          }
        }
      }
      push @items, item($where->(), $buffer) if $buffer =~ /\S/;
      return @items;
    }
    sub number {
      my ($given) = @_;
      return undef unless defined $given &&
        $given =~ /^([+-]?) ?(0[xX]0*[0-9a-fA-F]{1,8}|0[0-3]?[0-7]{0,10}|[1-9]\d{0,9})([uUlL]*)$/;
      my ($sign, $digits, $suffix) = ($1, $2, $3);
      return undef if $sign eq "-" && ($suffix =~ /u/i || $digits =~ /^0/ && oct($digits) > 2147483647);
      my $value = $digits =~ /^0/ ? oct($digits) : $digits;
      return $sign eq "-" ? -$value : $value;
    }
    sub constant {
      my ($line) = @_;
      my ($value) = $line =~ /^#\s*define \w+(?: (.*))?$/ or return 0;
      $value //= "";
      $value =~ s/$literal/0/g;
      return 0 if $value =~ /[,;{}#\[\]]|\b(?:_\w*|alignas|asm)\b/;
      1 while $value =~ s/\([^()]*\)/ /;
      return $value !~ /[()]/;
    }
    sub enumerators {
      my ($before, $after) = @_;
      my ($value, $negative, @why) = (-1, 0);
      for my $at (0 .. $#$after) {
        my ($name, $given) = $after->[$at] =~ /^(\w+)(?: ?= ?(.*))?$/;
        $value = !defined $name ? undef : defined $given ? number($given) : defined $value ? $value + 1 : undef;
        if ($at < @$before) {
          $negative ||= defined $value && $value < 0;
          next;
        }
        next if defined $value && $value <= 2147483647 && $value >= ($negative ? -2147483648 : 0);
        push @why, "an enumerator that could change its enum\x27s size or sign: $after->[$at]";
      }
      return @why;
    }
    my $old_source = slurp($old_path);
    (my $bare = $old_source) =~ s/$literal/ /g;
    my %named = map { $_ => 1 } $bare =~ /\b[A-Za-z_]\w*/g;
    my %grows = map { $_ => 1 } qw(bc_host bc_api);
    my %new;
    push @{$new{$_->{key}}}, $_ for items(slurp($new_path));
    my @why;
    for my $old (items($old_source)) {
      my $now = $new{$old->{key}} && shift @{$new{$old->{key}}};
      if (!$now) {
        push @why, "gone or changed: $old->{text}";
        next;
      }
      next if $now->{text} eq $old->{text};
      if ($old->{kind} eq "aggregate" && $now->{kind} eq "aggregate" && $now->{head} eq $old->{head} &&
          $now->{tail} eq $old->{tail} && ($grows{$old->{name}} || $old->{tag} eq "enum")) {
        my @before = @{$old->{members}};
        my @after = @{$now->{members}};
        if (@after < @before || join("\0", @before) ne join("\0", @after[0 .. $#before])) {
          push @why, "$old->{tag} $old->{name} changed other than at its end";
          next;
        }
        if ($grows{$old->{name}}) {
          push @why, "an entry of $old->{name} that isn\x27t a function pointer: $_"
            for grep { !/^[\w\s*]+\(\* ?\w+\) ?(\((?:[^()]|(?1))*\))$/ } @after[@before .. $#after];
        }
        push @why, enumerators(\@before, \@after) if $old->{tag} eq "enum";
        next;
      }
      push @why, "changed: $old->{text}";
    }
    for my $left (map { @$_ } values %new) {
      if ($left->{text} =~ /\b_Pragma\b/) {
        push @why, "a new _Pragma: $left->{text}";
      } elsif ($left->{kind} eq "define") {
        push @why, "a macro over a name the header already has: $left->{text}" if $named{$left->{name}};
        push @why, "a macro that isn\x27t a plain constant: $left->{text}" unless constant($left->{text});
      } elsif ($left->{kind} eq "export") {
        push @why, "a new export an older engine lacks, which belongs in bc_api: $left->{text}";
      } elsif ($left->{kind} eq "directive") {
        push @why, "a new directive: $left->{text}";
      }
    }
    exit 0 unless @why;
    for my $why ((sort @why)[0 .. ($#why < 4 ? $#why : 4)]) {
      $why = substr($why, 0, 157) . "..." if length $why > 160;
      print STDERR "core-same: $file: $why\n";
    }
    exit 1;
  ' "$3" "$texts/old" "$texts/new" || status=$?
  rm -rf "$texts"
  trap - INT TERM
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
