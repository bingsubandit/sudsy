a="x "\""$v"\"" y"
d=($(cmd "$a"))
l+=($dl)
x=($dl "q" "$m")
flunk "failed: $@"
echo "a ${s[@]} b"
echo "$@" "${s[@]}"
PGHOST= psql
IFS= read -r line
PGHOST=db psql
unset words[0]
unset "words[0]"
[[ $a == $b ]]
[[ $a == "$b" ]]
x=$(echo "$y")
x=$(echo "a" | tr a b)
x=$(echo "a b")
x=$(echo -n a)
[[ $(ps | grep x) ]]
for l in $(cat file); do :; done
for l in "$@"; do :; done
eval "f ${args[@]}"
A=1 echo "$A"
A=1 cmd "$B"
A=1 cmd "$A_"
echo "$FUNCNAME" "${FUNCNAME[0]}"
data=${data}$(f "$res" "A")
docker "${opts[@]:+"${opts[@]}"}" "${opts[@]:-"${o[@]}"}" info
docker "x${opts[@]:+"${opts[@]}"}" info
[[ $OSTYPE == $1* ]]
[[ $a == ${b}x ]]
[[ $a == $b.txt ]]
[[ $a = ${b:-x} ]]
