status_when_it_can_not_start=90
letters_in_a_secret=32
is_other_user=${2:+yes}
give_up() {
    stty echo 2>/dev/null
    exit $status_when_it_can_not_start
}
for program in cat id mktemp od rm rmdir sed stty tr; do
    command -v $program >/dev/null || give_up
done
( : </dev/tty ) 2>/dev/null || give_up
stty -echo || give_up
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
    give_up
}
question=f\(\)\ \{\ local\ word=works\;\ echo\ prompt\$word\;\ \}\;\ f
runs_commands_in_prompt() {
    case $(PS1=\$\($question\) ENV= $shell +m -i </dev/null 2>&1) in
        *promptworks*) return 0;;
    esac
    return 1
}
find_kind_by_version() {
    case ${shell##*/}\ $(LC_ALL=C $shell --version </dev/null 2>/dev/null) in
        *bash*version\ [123].*) kind=old\ bash;;
        *bash*) kind=bash;;
        *) runs_commands_in_prompt && kind=sh;;
    esac
}
newline=$(echo; echo x)
newline=${newline%x}
user=$(id -un)
find_own_shell() {
    shell=${SHELL:-$(getent passwd $user || grep ^$user: /etc/passwd)}
    shell=${shell##*:}
}
shell=$3
[ ${shell:-own} = own ] && find_own_shell
kind=other
case ${shell##*/} in
    zsh) kind=zsh;;
    bash) find_kind_by_version;;
    sh | dash | ash) kind=other\ sh; find_kind_by_version;;
esac
can_make_folder_in() {
    rmdir $(mktemp -d $1/omegaterm.XXXXXX)
}
find_temporary_folder() {
    temporary_folder=${TMPDIR:-/tmp}
    [ ${is_other_user:-no} = no ] || [ -O $temporary_folder ] || temporary_folder=/tmp
    can_make_folder_in $temporary_folder && return
    temporary_folder=/tmp
    can_make_folder_in $temporary_folder || give_up
}
case $kind in
    other*) ;;
    *) { find_temporary_folder; } 2>/dev/null;;
esac
secret=$(od -An -v -N16 -tx1 /dev/urandom | tr -dc 0-9a-f)
[ ${#secret} = $letters_in_a_secret ] || give_up
printf %s ESCAPE]9278\;NUMBER\;there\;$secret\;$kind\;$(encode $user)\;$(encode $HOME)BELL
receive omegaterm-begin
early=$received
receive omegaterm-program
eval $received
