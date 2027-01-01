omegaterm_send_names() {
    :
}

omegaterm_decode() {
    REPLY=$(printf '%bx' "${1//\%/\\x}")
    REPLY=${REPLY%x}
}

omegaterm_read_file() {
    REPLY=$(<"$1")
}

omegaterm_report_at_prompt() {
    emulate -L zsh
    setopt null_glob
    local LC_ALL=C
    local -a commands_of_shell
    omegaterm_report_place
    omegaterm_tell "$1"
    commands_of_shell=(${(ko)aliases} ${(ko)builtins} ${${(ko)functions}:#(omegaterm_*|_*)})
    omegaterm_report_commands "${(F)commands_of_shell}"
    omegaterm_report_programs
}

functions[omegaterm_draw_prompt]=${functions[omegaterm_hide_prompt]}

omegaterm_hide_prompt() {
    omegaterm_report_at_prompt "$1"
    omegaterm_draw_prompt listening
}

omegaterm_list_files() {
    emulate -L zsh
    setopt null_glob
    setopt case_paths 2>/dev/null && setopt no_case_glob
    local LC_ALL=C
    omegaterm_tell_files "${1%% *}" "${1#* }"
}

omegaterm_answer() {
    emulate -L zsh
    local question
    IFS= read -r -d ';' question </dev/tty
    omegaterm_decode "${question[2,-1]}"
    case $question[1] in
        r)
            BUFFER=$REPLY
            zle accept-line
            return
            ;;
        f) omegaterm_list_files "$REPLY" ;;
        m) omegaterm_switch_marker "$REPLY" ;;
        g) omegaterm_tell_changes "$REPLY" ;;
    esac
    omegaterm_tell listening
}

omegaterm_leave() {
    setopt local_options no_xtrace no_err_exit no_err_return
    [ "${ZSH_SUBSHELL:-0}" = 0 ] || return 0
    omegaterm_remove_start_file 2>/dev/null
    omegaterm_remove_folder
}

omegaterm_bind_question_key() {
    local keymap
    zle -N omegaterm_answer
    for keymap in emacs viins vicmd; do
        bindkey -M $keymap '^N' omegaterm_answer
    done
}

omegaterm_bind_question_key
[ -z "$omegaterm_removes_folder" ] || zshexit_functions+=(omegaterm_leave)
