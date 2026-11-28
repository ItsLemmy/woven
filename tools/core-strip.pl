# The C, C++ and Objective-C as the compiler reads it, for tools/core-same.sh's comparison and
# tools/engine-key.sh's hash, so the two can't disagree on what a comment-only edit is (#2195): lines
# joined by a backslash first, as the compiler does before it reads comments, comments out, each as
# one space, runs of spaces as one, and no blank lines. String and character literals keep their own
# spacing. Run as a script, it prints stdin stripped.
use strict;
use warnings;

sub strip {
  local $_ = shift;
  s/\r\n/\n/g;
  s/\\\n//g;
  my $literal = qr/"(?:\\.|[^"\\\n])*"|\x27(?:\\.|[^\x27\\\n])*\x27/;
  s{($literal)|//[^\n]*|/\*.*?\*/}{defined $1 ? $1 : " "}gse;
  s{($literal)|[ \t\f]+}{defined $1 ? $1 : " "}ge;
  s/^ +| +$//mg;
  s/\n\n+/\n/g;
  s/^\n//;
  return $_;
}

unless (caller) {
  local $/;
  my $in = <STDIN>;
  print strip(defined $in ? $in : "");
}
1;
