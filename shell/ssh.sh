omegaterm_ssh_options_with_value=BbcDEeFIiJLlmOopPQRSWw
omegaterm_plain_destinations=' '
omegaterm_longest_wait_after_ssh=3

omegaterm_read_ssh_option() {
    local letter='' rest=${1#-}
    while [ -n "$rest" ]; do
        letter=${rest%"${rest#?}"}
        rest=${rest#?}
        omegaterm_ssh_letters=$omegaterm_ssh_letters$letter
        case $omegaterm_ssh_options_with_value in
            *"$letter"*)
                [ -n "$rest" ]
                return
                ;;
        esac
    done
}

omegaterm_read_ssh_word() {
    if [ -n "$omegaterm_destination" ]; then
        omegaterm_has_command=yes
        return
    fi
    omegaterm_destination=$1
}

omegaterm_read_ssh_arguments() {
    while [ $# -gt 0 ] && [ "$1" != -- ]; do
        case $1 in
            -?*) omegaterm_read_ssh_option "$1" || [ $# -eq 1 ] || shift ;;
            *) omegaterm_read_ssh_word "$1" ;;
        esac
        shift
    done
    [ $# -eq 0 ] || shift
    while [ $# -gt 0 ]; do
        omegaterm_read_ssh_word "$1"
        shift
    done
}

omegaterm_read_name_in_address() {
    case $1 in
        '['*)
            REPLY=${1#'['}
            REPLY=${REPLY%%']'*}
            ;;
        *) REPLY=${1%%:*} ;;
    esac
}

omegaterm_read_shown_name() {
    local name=${1#ssh://}
    name=${name##*@}
    case $1 in
        ssh://*) omegaterm_read_name_in_address "${name%%/*}" ;;
        *) REPLY=$name ;;
    esac
}

omegaterm_use_ssh_setting() {
    case "$1 $2" in
        'hostname '*) omegaterm_ssh_host=$2 ;;
        'port '*) omegaterm_ssh_port=$2 ;;
        'user '*) omegaterm_ssh_user=$2 ;;
        'remotecommand none') ;;
        'remotecommand '* | 'requesttty no' | 'requesttty false') omegaterm_opens_login='' ;;
        'sessiontype none' | 'sessiontype subsystem') omegaterm_opens_login='' ;;
        'stdinnull yes' | 'stdinnull true') omegaterm_opens_login='' ;;
        'forkafterauthentication yes' | 'forkafterauthentication true') omegaterm_opens_login='' ;;
    esac
}

omegaterm_read_ssh_settings() {
    local name value
    omegaterm_opens_login=yes
    while IFS=' ' read -r name value; do
        omegaterm_use_ssh_setting "$name" "$value"
    done <<OMEGATERM_SETTINGS
$(command ssh -G "$@" 2>/dev/null)
OMEGATERM_SETTINGS
    [ -n "$omegaterm_ssh_host" ] || omegaterm_opens_login=''
}

omegaterm_is_ssh_login() {
    omegaterm_read_ssh_arguments "$@"
    [ -n "$omegaterm_destination" ] || return 1
    [ -z "$omegaterm_has_command" ] || return 1
    case $omegaterm_ssh_letters in
        *[GOQVNWfns]*) return 1 ;;
    esac
    omegaterm_read_ssh_settings "$@"
    [ -n "$omegaterm_opens_login" ]
}

omegaterm_resolved_destination() {
    REPLY="$omegaterm_ssh_user@$omegaterm_ssh_host:$omegaterm_ssh_port"
}

omegaterm_is_plain_destination() {
    omegaterm_resolved_destination
    case $omegaterm_plain_destinations in
        *" $REPLY "*) return 0 ;;
    esac
    return 1
}

omegaterm_remember_plain_destination() {
    omegaterm_resolved_destination
    omegaterm_plain_destinations="$omegaterm_plain_destinations$REPLY "
}

omegaterm_make_ssh_command() {
    local escape bell
    escape=$(printf '\033')
    bell=$(printf '\007')
    omegaterm_ssh_number=$(command od -An -v -N16 -tx1 /dev/urandom | command tr -dc 0-9a-f)
    [ ${#omegaterm_ssh_number} -eq 32 ] || return 1
    IFS= read -r omegaterm_ssh_command <"$omegaterm_folder/ssh-start" || return 1
    omegaterm_ssh_command=${omegaterm_ssh_command/ESCAPE/$escape}
    omegaterm_ssh_command=${omegaterm_ssh_command/BELL/$bell}
    omegaterm_ssh_command=${omegaterm_ssh_command/NUMBER/$omegaterm_ssh_number}
}

omegaterm_announce_ssh() {
    local value message="connecting;$omegaterm_ssh_number"
    omegaterm_read_shown_name "$omegaterm_destination"
    for value in "$REPLY" "$omegaterm_ssh_host" "$omegaterm_ssh_port" "$omegaterm_ssh_user"; do
        omegaterm_encode "$value"
        message="$message;$REPLY"
    done
    omegaterm_tell "$message"
}

omegaterm_is_at_a_terminal() {
    [ -t 0 ] && [ -t 1 ]
}

omegaterm_begin_ssh() {
    omegaterm_is_at_a_terminal || return 1
    [ ! -e "$omegaterm_folder/plain-ssh" ] || return 1
    omegaterm_is_ssh_login "$@" || return 1
    omegaterm_is_plain_destination && return 1
    omegaterm_make_ssh_command || return 1
    omegaterm_announce_ssh
}

omegaterm_read_answer_after_ssh() {
    local line='' early='' answer=''
    while [ -z "$answer" ] && IFS= read -r -t $omegaterm_longest_wait_after_ssh line; do
        case $line in
            *omegaterm-again) answer=again ;;
            *omegaterm-done) answer=done ;;
            *) early=$early$line$1 ;;
        esac
    done
    [ -z "$answer" ] || early=$early${line%omegaterm-$answer}
    if [ -n "$early" ]; then
        omegaterm_encode "$early"
        omegaterm_tell "typed;$REPLY"
    fi
    [ "$answer" = again ]
}

omegaterm_must_connect_again() (
    line_break='
'
    trap '' INT
    earlier_mode=$(command stty -g)
    command stty -echo
    omegaterm_tell "disconnected;$omegaterm_ssh_number;$omegaterm_ssh_status"
    omegaterm_read_answer_after_ssh "$line_break"
    answer=$?
    command stty "$earlier_mode"
    exit $answer
)

omegaterm_finish_ssh() {
    if [ $omegaterm_ssh_status -ge 1 ] && [ $omegaterm_ssh_status -le 128 ]; then
        omegaterm_must_connect_again
        return
    fi
    omegaterm_tell "disconnected;$omegaterm_ssh_number;$omegaterm_ssh_status"
    return 1
}

omegaterm_run_ssh() {
    [ -z "${ZSH_VERSION-}" ] || emulate -L zsh
    local REPLY='' omegaterm_ssh_letters='' omegaterm_destination='' omegaterm_has_command=''
    local omegaterm_ssh_host='' omegaterm_ssh_port='' omegaterm_ssh_user='' omegaterm_opens_login=''
    local omegaterm_ssh_number='' omegaterm_ssh_command='' omegaterm_ssh_status=0
    if ! omegaterm_begin_ssh "$@"; then
        command ssh "$@" 2>&3 3>&-
        return
    fi
    /usr/bin/env ssh -t "$@" "$omegaterm_ssh_command" 2>&3 3>&- || omegaterm_ssh_status=$?
    omegaterm_finish_ssh || return $omegaterm_ssh_status
    omegaterm_remember_plain_destination
    command ssh "$@" 2>&3 3>&-
}

if ! declare -f ssh >/dev/null; then
    function ssh {
        { omegaterm_run_ssh "$@"; } 3>&2 2>/dev/null
    }
fi
