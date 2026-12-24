omegaterm_send_names() {
    :
}

omegaterm_report_at_prompt() {
    local LC_ALL=C
    set +f
    shopt -s nullglob
    shopt -u dotglob failglob
    omegaterm_report_place
    omegaterm_tell "$omegaterm_ready_message"
    omegaterm_report_commands "$(compgen -a; compgen -b; compgen -A function)"
    omegaterm_report_programs
}

omegaterm_list_files() (
    LC_ALL=C
    set +f
    shopt -s nullglob
    shopt -u dotglob failglob
    omegaterm_tell_files "${1%% *}" "${1#* }"
)

omegaterm_command_starts() {
    case $BASH_COMMAND in
        omegaterm_answer*) ;;
        *) omegaterm_tell running ;;
    esac
    return $omegaterm_exit_code
}

omegaterm_answer() {
    local question
    IFS= read -r -d ';' question
    omegaterm_decode "${question:1}"
    case ${question:0:1} in
        r)
            READLINE_LINE=$REPLY
            READLINE_POINT=${#REPLY}
            ;;
        f) omegaterm_list_files "$REPLY" ;;
        m) omegaterm_switch_marker "$REPLY" ;;
    esac
    omegaterm_watch_for_command
}

omegaterm_bind_question_key() {
    local keymap
    for keymap in emacs-standard vi-insert vi-command; do
        bind -m $keymap -x '"\C-n": { omegaterm_answer "$_"; } 2>/dev/null || :'
    done
}

omegaterm_remove_folder() {
    local status=$?
    [ -n "${omegaterm_folder-}" ] && rm -rf "$omegaterm_folder"
    return "$status"
}

omegaterm_chain_exit_trap() {
    local existing
    existing=$(trap -p EXIT)
    if [ -z "$existing" ]; then
        trap omegaterm_remove_folder EXIT
        return
    fi
    existing=${existing#trap -- \'}
    existing=${existing%\' EXIT}
    existing=${existing//\'\\\'\'/\'}
    trap "omegaterm_remove_folder; $existing" EXIT
}

omegaterm_prompt='\[$({ omegaterm_report_at_prompt >/dev/tty || :; omegaterm_tell listening; } 2>/dev/null)\]'
omegaterm_bind_question_key
omegaterm_chain_exit_trap
