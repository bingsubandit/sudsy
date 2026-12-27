rm "$(cat list)"
rm "$(cat list)"
rm a"$(b)" "`c`"
rm '$(literal)' "$(ok)"
echo $((1 + 2))
diff <(sort a) <(sort b); echo <(date)
rm "$file" "${dir}/x" "$file" '$file' "$1" $?
rm "--opt=$value" "x $y"
cp "$@" dir
cp "$@" dir "${arr[@]}" "${arr[@]}"
cp "$*" dir "${arr[*]}"
now=`date`
echo "`date`" "`date`" 'a`b`'
[ -n "`foo`" ]
[ "$x" -eq 0 ]
[[ $x = $y ]] && [[ -n $(foo) ]]
export out=$(make)
local out="$(make)" x=1
declare plain=1
for f in $files; do :; done
