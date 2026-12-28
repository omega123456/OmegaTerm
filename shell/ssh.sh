omegaterm_ssh_options_with_value=BbcDEeFIiJLlmOopPQRSWw
omegaterm_plain_destinations=' '
omegaterm_lowest_status_of_a_refused_ssh=1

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

omegaterm_announce_ssh() {
    omegaterm_read_shown_name "$omegaterm_destination"
    omegaterm_announce connecting \
        "$REPLY" "$omegaterm_ssh_host" "$omegaterm_ssh_port" "$omegaterm_ssh_user" "$omegaterm_ssh_letters"
}

omegaterm_begin_ssh() {
    omegaterm_is_at_a_terminal || return 1
    [ ! -e "$omegaterm_folder/plain-ssh" ] || return 1
    omegaterm_takes_assignments_from_arguments && return 1
    omegaterm_is_ssh_login "$@" || return 1
    omegaterm_is_plain_destination && return 1
    omegaterm_make_number || return 1
    omegaterm_make_start "$omegaterm_number" || return 1
    omegaterm_ssh_command=$REPLY
    omegaterm_announce_ssh
}

omegaterm_run_ssh() {
    [ -z "${ZSH_VERSION-}" ] || emulate -L zsh
    local REPLY='' omegaterm_ssh_letters='' omegaterm_destination='' omegaterm_has_command=''
    local omegaterm_ssh_host='' omegaterm_ssh_port='' omegaterm_ssh_user='' omegaterm_opens_login=''
    local omegaterm_number='' omegaterm_ssh_command='' omegaterm_status=0
    if ! omegaterm_begin_ssh "$@"; then
        command ssh "$@" 2>&9 9>&-
        return
    fi
    /usr/bin/env ssh -t "$@" "$omegaterm_ssh_command" 2>&9 9>&- || omegaterm_status=$?
    omegaterm_must_start_again $omegaterm_lowest_status_of_a_refused_ssh || return $omegaterm_status
    omegaterm_remember_plain_destination
    command ssh "$@" 2>&9 9>&-
}

if ! declare -f ssh >/dev/null; then
    function ssh {
        if { omegaterm_is_descriptor_9_taken; } 2>/dev/null; then
            command ssh "$@"
            return
        fi
        { omegaterm_run_ssh "$@"; } 9>&2 2>/dev/null
    }
fi
