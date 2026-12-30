busybox_hex() {
    hexdump -v -e 1/1\ $quote%02x$quote
}
busybox_random() {
    hexdump -v -n 16 -e 1/1\ $quote%02x$quote /dev/urandom
}
busybox_folder() {
    suffix=$(busybox_random) || return 1
    [ ${#suffix} = $letters_in_a_secret ] || return 1
    folder=/tmp/omegaterm.$suffix
    (umask 077 && mkdir $folder)
}
busybox_login() {
    [ x$is_other_user = x ] && [ ${shell:-own} = own ] || return 1
    shell=${SHELL:-/bin/sh}
    case $shell in
        /bin/sh | /bin/ash) ;;
        *) return 1;;
    esac
    [ -r /proc/self/stat ] || return 1
    quote=$(printf \\042)
    for program in cat hexdump kill mkdir printf rm rmdir sed stty tr trap; do
        type $program >/dev/null 2>&1 || return 1
    done
    user=${USER:-$LOGNAME}
    clean=$(printf %s $user | tr -cd A-Za-z0-9_.-)
    [ x$user = x$clean ] || return 1
    [ ${#user} -gt 0 ] || return 1
    busybox_folder || return 1
    probe=$folder/probe
    printf %s set\ -m\ \&\&\ PS1=\\\\[omega-ready\\\\] >$probe
    answer=$(ENV=$probe $shell -i </dev/null 2>&1)
    rm -f $probe
    rmdir $folder || return 1
    case $answer in
        *omega-ready) return 0;;
    esac
    return 1
}
select_tools() {
    normal_tools 2>/dev/null && return
    busybox_login 2>/dev/null || give_up
    kind=busybox
}
select_tools
