if [ $? -eq 0 ]; then :; fi
if [ "$?" != 0 ]; then :; fi
[ $x -eq 0 ]
[ -f a ] || [ -f b ]
[ -a file ]
[ "$a" = b ] && [ -d c ]
[ -f a -o -f b -o -f c ]
[[ -f a && -f b ]]
[ ! -z "$x" ]
[ ! -n "$x" ]
[ -z "$x" ]
for f in $(ls); do :; done
for f in `ls /tmp`; do :; done
for f in *.txt; do :; done
for f in $(find . -name x); do :; done
find . -print0 | xargs -0 rm
find . -print0 | xargs -0 rm
find . | xargs -0 rm
find . -name x | wc -l
