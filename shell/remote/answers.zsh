omegaterm_send_names() {
    :
}

omegaterm_report_at_prompt() {
    emulate -L zsh
    setopt null_glob
    local LC_ALL=C
    local -a commands_of_shell
    omegaterm_report_place
    omegaterm_tell $1
    commands_of_shell=(${(ko)aliases} ${(ko)builtins} ${${(ko)functions}:#(omegaterm_*|_*)})
    omegaterm_report_commands "${(F)commands_of_shell}"
    omegaterm_report_programs
}

functions[omegaterm_draw_prompt]=$functions[omegaterm_hide_prompt]

omegaterm_hide_prompt() {
    omegaterm_report_at_prompt $1
    omegaterm_draw_prompt listening
}

omegaterm_list_files() {
    emulate -L zsh
    setopt null_glob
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
    esac
    omegaterm_tell listening
}

omegaterm_bind_question_key() {
    local keymap
    zle -N omegaterm_answer
    for keymap in emacs viins vicmd; do
        bindkey -M $keymap '^N' omegaterm_answer
    done
}

omegaterm_remove_folder() {
    setopt local_options no_xtrace no_err_exit no_err_return
    [ "${ZSH_SUBSHELL:-0}" = 0 ] || return 0
    [ -n "${omegaterm_folder-}" ] && rm -rf "$omegaterm_folder"
}

omegaterm_bind_question_key
zshexit_functions+=(omegaterm_remove_folder)
