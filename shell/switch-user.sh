omegaterm_plain_users=' '
omegaterm_start_folder=''
omegaterm_sudo_forgets_passwords=''
omegaterm_lowest_status_of_a_refused_switch=2

omegaterm_note_sudo_value() {
    case $omegaterm_waiting_option in
        u) omegaterm_wanted_user=$1 ;;
        g) omegaterm_wanted_group=$1 ;;
    esac
    case $omegaterm_waiting_option in
        [ugp]) omegaterm_question+=("-$omegaterm_waiting_option" "$1") ;;
    esac
    omegaterm_waiting_option=''
}

omegaterm_read_sudo_letters() {
    local letter='' rest=${1#-}
    while [ -n "$rest" ]; do
        letter=${rest%"${rest#?}"}
        rest=${rest#?}
        case $letter in
            [si]) omegaterm_opened_shell=$omegaterm_opened_shell$letter ;;
            [EH]) ;;
            [ugpDrtT])
                omegaterm_waiting_option=$letter
                [ -z "$rest" ] || omegaterm_note_sudo_value "$rest"
                return
                ;;
            *) return 1 ;;
        esac
    done
}

omegaterm_read_long_sudo_option() {
    case $1 in
        --shell) omegaterm_read_sudo_letters -s ;;
        --login) omegaterm_read_sudo_letters -i ;;
        --user) omegaterm_read_sudo_letters -u ;;
        --group) omegaterm_read_sudo_letters -g ;;
        --prompt) omegaterm_read_sudo_letters -p ;;
        --chdir) omegaterm_read_sudo_letters -D ;;
        --role) omegaterm_read_sudo_letters -r ;;
        --type) omegaterm_read_sudo_letters -t ;;
        --command-timeout) omegaterm_read_sudo_letters -T ;;
        --preserve-env | --set-home) ;;
        *) return 1 ;;
    esac
}

omegaterm_read_long_sudo_option_with_value() {
    omegaterm_read_long_sudo_option "${1%%=*}" || return 1
    [ -n "$omegaterm_waiting_option" ] || return 1
    omegaterm_note_sudo_value "${1#*=}"
}

omegaterm_read_sudo_word() {
    if [ -n "$omegaterm_waiting_option" ]; then
        omegaterm_note_sudo_value "$1"
        return
    fi
    case $1 in
        --) omegaterm_has_only_a_command_left=yes ;;
        --preserve-env=*) ;;
        --*=*) omegaterm_read_long_sudo_option_with_value "$1" ;;
        --*) omegaterm_read_long_sudo_option "$1" ;;
        -*) omegaterm_read_sudo_letters "$1" ;;
    esac
}

omegaterm_belongs_to_sudo() {
    [ -z "$omegaterm_waiting_option" ] || return 0
    [ -z "$omegaterm_has_only_a_command_left" ] || return 1
    case $1 in
        -?* | *=*) return 0 ;;
    esac
    return 1
}

omegaterm_read_sudo_call() {
    omegaterm_call=(sudo)
    omegaterm_question=(/usr/bin/env sudo)
    while [ $# -gt 0 ] && omegaterm_belongs_to_sudo "$1"; do
        omegaterm_read_sudo_word "$1" || return 1
        omegaterm_call+=("$1")
        shift
    done
    [ -z "$omegaterm_waiting_option" ] || return 1
    case $omegaterm_opened_shell in
        s | i) [ $# -eq 0 ] ;;
        '') omegaterm_read_command_of_sudo "$@" ;;
        *) return 1 ;;
    esac
}

omegaterm_read_command_of_sudo() {
    local program=${1-}
    case $program in
        su | /*/su)
            shift
            omegaterm_asks_sudo_first=yes
            omegaterm_wanted_user=root
            omegaterm_wanted_group=''
            omegaterm_read_su_words "$program" "$@"
            ;;
        *[!A-Za-z0-9_./+-]*) return 1 ;;
        bash | zsh | sh | /*/bash | /*/zsh | /*/sh)
            shift
            omegaterm_asks_sudo_first=yes
            omegaterm_named_shell=$program
            omegaterm_command=("$program")
            omegaterm_read_shell_options "$@"
            ;;
        *) return 1 ;;
    esac
}

omegaterm_read_shell_options() {
    local option=''
    for option in "$@"; do
        case $option in
            -i) ;;
            -l | -il | -li | --login) omegaterm_start_kind=login ;;
            *) return 1 ;;
        esac
    done
}

omegaterm_read_su_letters() {
    local letter='' rest=${1#-}
    while [ -n "$rest" ]; do
        letter=${rest%"${rest#?}"}
        rest=${rest#?}
        case $letter in
            l) omegaterm_start_kind=login ;;
            [mp]) ;;
            [sgGw])
                [ -n "$rest" ] || omegaterm_waiting_option=$letter
                return
                ;;
            *) return 1 ;;
        esac
    done
}

omegaterm_read_su_word() {
    if [ -n "$omegaterm_waiting_option" ]; then
        omegaterm_waiting_option=''
        return
    fi
    [ -z "$omegaterm_names_user" ] || return 1
    case $1 in
        - | --login) omegaterm_start_kind=login ;;
        --preserve-environment) ;;
        --shell=* | --group=* | --supp-group=* | --whitelist-environment=*) ;;
        --shell | --group | --supp-group | --whitelist-environment) omegaterm_waiting_option=$1 ;;
        '' | --*) return 1 ;;
        -*) omegaterm_read_su_letters "$1" ;;
        *)
            omegaterm_names_user=yes
            omegaterm_wanted_user=$1
            ;;
    esac
}

omegaterm_read_su_words() {
    local word=''
    omegaterm_su=$1
    omegaterm_command=("$@")
    shift
    for word in "$@"; do
        omegaterm_read_su_word "$word" || return 1
    done
    [ -z "$omegaterm_waiting_option" ]
}

omegaterm_is_in_a_subshell() {
    [ "${BASH_SUBSHELL:-${ZSH_SUBSHELL-}}" != 0 ]
}

omegaterm_is_switched_off() {
    [ -e "$omegaterm_folder/plain-sudo" ]
}

omegaterm_opens_a_shell() {
    omegaterm_is_at_a_terminal || return 1
    omegaterm_is_in_a_subshell && return 1
    omegaterm_is_switched_off && return 1
    omegaterm_takes_assignments_from_arguments && return 1
    omegaterm_read_call "$@"
}

omegaterm_read_call() {
    if [ "$1" = sudo ]; then
        shift
        omegaterm_read_sudo_call "$@"
        return
    fi
    omegaterm_call=()
    omegaterm_read_su_words "$@"
}

omegaterm_name_the_user_of_a_group() {
    [ -z "$omegaterm_wanted_user" ] || return 0
    omegaterm_wanted_user=root
    [ -z "$omegaterm_wanted_group" ] || omegaterm_wanted_user=$(command id -un)
}

omegaterm_is_plain_user() {
    case $omegaterm_plain_users in
        *" $omegaterm_wanted_user "*) return 0 ;;
    esac
    return 1
}

omegaterm_belongs_to_person() {
    [ ! -L "$1" ] && [ -O "$1" ]
}

omegaterm_has_start_folder() {
    [ -d "$omegaterm_start_folder" ] && omegaterm_belongs_to_person "$omegaterm_start_folder"
}

omegaterm_has_start_file() {
    omegaterm_has_start_folder || return 1
    [ -f "$omegaterm_start_folder/start" ] || return 1
    [ -s "$omegaterm_start_folder/start" ] || return 1
    [ -r "$omegaterm_start_folder/start" ] || return 1
    omegaterm_belongs_to_person "$omegaterm_start_folder/start"
}

omegaterm_refresh_start_file() {
    command touch -c "$omegaterm_start_folder" "$omegaterm_start_folder/start"
    omegaterm_has_start_file
}

omegaterm_write_whole_file() {
    # bash 3.2 prints text that it could not write later on, unless a subshell of its own has written it.
    (printf '%s\n' "$2") >|"$1"
    [ "$(command cat "$1")" = "$2" ]
}

omegaterm_note_start_folder() (
    umask 077
    omegaterm_write_whole_file "$omegaterm_folder/start-folder" "$omegaterm_start_folder"
)

omegaterm_fill_start_folder() {
    omegaterm_note_start_folder || return 1
    omegaterm_write_whole_file "$omegaterm_start_folder/start" "$1" || return 1
    command chmod 644 "$omegaterm_start_folder/start" && command chmod 755 "$omegaterm_start_folder"
}

omegaterm_write_start_file() {
    omegaterm_has_start_folder && command rmdir "$omegaterm_start_folder"
    omegaterm_start_folder=$(command mktemp -d /tmp/omegaterm-start.XXXXXX) || return 1
    omegaterm_fill_start_folder "$1" && return
    omegaterm_remove_start_file
    omegaterm_start_folder=''
    return 1
}

omegaterm_remove_start_file() {
    omegaterm_has_start_folder || return 0
    command rm -f "$omegaterm_start_folder/start"
    command rmdir "$omegaterm_start_folder"
}

omegaterm_make_start_file() {
    omegaterm_has_start_file && return
    omegaterm_make_start '$1' || return 1
    REPLY=${REPLY#*\'}
    omegaterm_write_start_file "${REPLY%\'}"
}

omegaterm_find_shell_for_script() {
    REPLY=/bin/sh
    # The sh of macOS is bash 3.2, which never notices in a script that a program was stopped.
    [ ! -x /bin/dash ] || REPLY=/bin/dash
}

omegaterm_find_shell_of_person() {
    local account=''
    REPLY=${SHELL-}
    [ -z "$REPLY" ] || return 0
    account=$(command id -un)
    REPLY=$(command getent passwd "$account" || command grep "^$account:" /etc/passwd ||
        command dscl . -read "/Users/$account" UserShell)
    REPLY=${REPLY##*[: ]}
}

omegaterm_find_wanted_shell() {
    REPLY=$omegaterm_named_shell
    [ "$omegaterm_opened_shell" != s ] || omegaterm_find_shell_of_person
    REPLY=${REPLY:-own}
}

omegaterm_offers_session_command() {
    case $(command "$omegaterm_su" --help 2>&1 </dev/null) in
        *--session-command*) return 0 ;;
    esac
    return 1
}

omegaterm_add_start_to_su() {
    if omegaterm_offers_session_command; then
        omegaterm_command+=(--session-command "$1")
        return
    fi
    [ -n "$omegaterm_names_user" ] || omegaterm_command+=(root)
    omegaterm_command+=(-c "$1")
}

omegaterm_add_start_to_command() {
    local shell_for_script='' wanted_shell=''
    local -a start
    omegaterm_find_shell_for_script
    shell_for_script=$REPLY
    omegaterm_find_wanted_shell
    wanted_shell=$REPLY
    start=(exec "$shell_for_script" "$omegaterm_start_folder/start"
        "$omegaterm_number" "$omegaterm_start_kind" "$wanted_shell")
    if [ -n "$omegaterm_su" ]; then
        omegaterm_add_start_to_su "${start[*]}"
        return
    fi
    if [ -n "$omegaterm_named_shell" ]; then
        omegaterm_command+=(-c "${start[*]}")
        return
    fi
    omegaterm_command=("${start[@]}")
}

omegaterm_prepare_switch() {
    omegaterm_opens_a_shell "$@" || return 1
    [ "$omegaterm_opened_shell" != i ] || omegaterm_start_kind=login
    omegaterm_name_the_user_of_a_group
    omegaterm_is_plain_user && return 1
    omegaterm_make_start_file || return 1
    omegaterm_make_number || return 1
    omegaterm_add_start_to_command
    omegaterm_call+=("${omegaterm_command[@]}")
}

omegaterm_lists_rules_without_password() {
    "${omegaterm_question[@]}" -n -l </dev/null >/dev/null
}

omegaterm_ask_about_command() {
    [ "$omegaterm_answer_of_sudo" != failed ] || return 0
    [ -z "$omegaterm_sudo_forgets_passwords" ] || return 0
    "${omegaterm_question[@]}" -n -l "${omegaterm_command[@]}" </dev/null >/dev/null ||
        omegaterm_answer_of_sudo=refused
}

omegaterm_find_out_whether_sudo_remembers() {
    omegaterm_lists_rules_without_password || omegaterm_sudo_forgets_passwords=yes
}

omegaterm_start_instead_of_function() {
    omegaterm_ask_about_command
    if [ $omegaterm_answer_of_sudo = allowed ] && omegaterm_refresh_start_file; then
        omegaterm_announce switching "$omegaterm_wanted_user"
        set -- "${omegaterm_call[@]}"
    fi
    exec /usr/bin/env "$@" 2>&9 9>&-
}

omegaterm_ask_for_password() (
    was_stopped=''
    trap 'was_stopped=yes' CONT
    # A subshell of zsh can hang if it waits for a stopped program itself, so sh waits for sudo.
    answer=$(command sh -c '"$@" 2>&9 9>&-; echo $?' sh "${omegaterm_question[@]}" -v)
    [ "$answer" = 0 ] || exit "${answer:-1}"
    [ -n "$was_stopped" ] || exit 0
    omegaterm_find_out_whether_sudo_remembers
    omegaterm_start_instead_of_function "$@"
)

omegaterm_let_sudo_ask_for_password() {
    omegaterm_ask_for_password "$@" && :
    omegaterm_status=$?
    if [ $omegaterm_status -ne 0 ]; then
        omegaterm_answer_of_sudo=failed
        return
    fi
    omegaterm_find_out_whether_sudo_remembers
}

omegaterm_ask_sudo_first() {
    [ -n "$omegaterm_asks_sudo_first" ] || return 0
    [ -z "$omegaterm_sudo_forgets_passwords" ] || return 0
    omegaterm_lists_rules_without_password || omegaterm_let_sudo_ask_for_password "$@"
    omegaterm_ask_about_command
}

omegaterm_run_plainly() {
    command "$@" 2>&9 9>&-
}

omegaterm_run_with_start() {
    local program=$1
    shift
    case $program in
        sudo) /usr/bin/env sudo "$@" 2>&9 9>&- ;;
        *) /usr/bin/env su "$@" 2>&9 9>&- ;;
    esac
}

omegaterm_switch_user() {
    if ! omegaterm_refresh_start_file; then
        omegaterm_run_plainly "$@"
        return
    fi
    omegaterm_announce switching "$omegaterm_wanted_user"
    omegaterm_run_with_start "${omegaterm_call[@]}" && :
    omegaterm_status=$?
    omegaterm_must_start_again $omegaterm_lowest_status_of_a_refused_switch || return $omegaterm_status
    omegaterm_plain_users="$omegaterm_plain_users$omegaterm_wanted_user "
    omegaterm_run_plainly "$@"
}

omegaterm_with_a_fresh_call() {
    local REPLY='' IFS=' ' omegaterm_number='' omegaterm_status=0 omegaterm_answer_of_sudo=allowed
    local omegaterm_wanted_user='' omegaterm_wanted_group='' omegaterm_start_kind=no-login
    local omegaterm_opened_shell='' omegaterm_named_shell='' omegaterm_su='' omegaterm_names_user=''
    local omegaterm_waiting_option='' omegaterm_has_only_a_command_left='' omegaterm_asks_sudo_first=''
    local -a omegaterm_call omegaterm_command omegaterm_question
    "$@"
}

omegaterm_follow_sudo_or_su() {
    if ! omegaterm_prepare_switch "$@"; then
        omegaterm_run_plainly "$@"
        return
    fi
    omegaterm_ask_sudo_first "$@"
    case $omegaterm_answer_of_sudo in
        allowed) omegaterm_switch_user "$@" ;;
        refused) omegaterm_run_plainly "$@" ;;
        failed) return $omegaterm_status ;;
    esac
}

omegaterm_run_sudo_or_su() {
    [ -z "${ZSH_VERSION-}" ] || emulate -L zsh
    omegaterm_with_a_fresh_call omegaterm_follow_sudo_or_su "$@"
}

if ! declare -f sudo >/dev/null; then
    function sudo {
        if { omegaterm_is_descriptor_9_taken; } 2>/dev/null; then
            command sudo "$@"
            return
        fi
        { omegaterm_run_sudo_or_su sudo "$@"; } 9>&2 2>/dev/null
    }
fi

if ! declare -f su >/dev/null; then
    function su {
        if { omegaterm_is_descriptor_9_taken; } 2>/dev/null; then
            command su "$@"
            return
        fi
        { omegaterm_run_sudo_or_su su "$@"; } 9>&2 2>/dev/null
    }
fi
