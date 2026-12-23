for program in cat id mktemp od rm sed stty tr; do
    command -v $program >/dev/null || exit 1
done
stty -echo || exit 1
IFS=
set -f
encode() {
    printf %s $1 | od -An -v -tx1 | tr -dc 0-9a-f | sed s/../%\&/g
}
receive() {
    received=
    while read -r line; do
        case $line in
            *$1) received=$received${line%$1}; return;;
        esac
        received=$received$line$newline
    done
    exit 1
}
newline=$(echo; echo x)
newline=${newline%x}
user=$(id -un)
shell=${SHELL:-$(getent passwd $user || grep ^$user: /etc/passwd)}
shell=${shell##*:}
kind=other
case ${shell##*/} in
    zsh) kind=zsh;;
    bash)
        kind=bash
        case $(LC_ALL=C $shell --version) in
            *version\ [123].*) kind=old\ bash;;
        esac;;
esac
secret=$(od -An -v -N16 -tx1 /dev/urandom | tr -dc 0-9a-f)
[ ${#secret} = 32 ] || exit 1
printf %s ESCAPE]9278\;NUMBER\;there\;$secret\;$kind\;$(encode $user)\;$(encode $HOME)BELL
receive omegaterm-begin
early=$received
receive omegaterm-program
eval $received
