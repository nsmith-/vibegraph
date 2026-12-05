#!/usr/bin/env perl
# Every crate function that executed in a callgrind profile's collected region,
# one `file<TAB>function` per line, sorted and unique.
#
# A function that ran has an `fn=` record, under the `fl=` (object source file)
# that precedes it; callgrind_annotate's report truncates, so the profile is
# read directly. Generic arguments and closure suffixes are dropped, so every
# monomorphisation of one source function is one line; `<T as Trait>::f` keeps
# its trait. Only files under vibegraph-lib/src and vibegraph-cli/src count.
#
# Usage: perl scripts/callgrind_crate_functions.pl <callgrind.out>
use strict;
use warnings;

my (%file_of_id, %name_of_id, %out);
my $file = '';
while (<>) {
    chomp;
    if (/^(c?f[lie]|cfl)=\((\d+)\)(?: (.*))?$/) {
        my ($kind, $id, $path) = ($1, $2, $3);
        $file_of_id{$id} = $path if defined $path;
        $file = $file_of_id{$id} // '' if $kind eq 'fl';
        next;
    }
    if (/^cfn=\((\d+)\) (.+)$/) {
        $name_of_id{$1} = $2;
        next;
    }
    next unless /^fn=\((\d+)\)(?: (.*))?$/;
    $name_of_id{$1} = $2 if defined $2;
    my $name = $name_of_id{$1} // next;
    next unless $file =~ m{/(vibegraph-(?:lib|cli)/src/.+)$};
    my $rel = $1;
    my $balanced = qr/(<(?:[^<>]|(?-1))*>)/;
    1 while $name =~ s/::\{[^{}]*\}//g;              # closures and shims
    1 while $name =~ s/(?<=[\w\]])$balanced//g;      # `Foo<f64>`, `[T; N]<..>`
    1 while $name =~ s/::$balanced//g;               # turbofish
    $name =~ s/^<([^<>]*)>::/$1::/;                  # `<Type>::f`, `<T as Trait>::f`
    $out{"$rel\t$name"} = 1;
}
print "$_\n" for sort keys %out;
