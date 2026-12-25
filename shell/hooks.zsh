omegaterm_encode() {
    emulate -L zsh
    setopt extendedglob no_multibyte
    local MATCH MBEGIN MEND
    REPLY=${1//(#m)[^A-Za-z0-9_.\/-]/%${(l:2::0:)$(([##16]#MATCH))}}
}

omegaterm_message() {
    REPLY=$'\e]9278;'$omegaterm_secret";$1"$'\a'
}

omegaterm_tell() {
    omegaterm_message "$1"
    print -rn -- "$REPLY"
}

omegaterm_collect_names() {
    emulate -L zsh
    setopt extendedglob rc_expand_param
    local name
    local -a exported records
    exported=(${(k)parameters[(R)*export*]})
    records=(n${(k)aliases} n${(k)builtins} n${${(k)functions}:#(omegaterm_*|_*)})
    for name in $exported; do
        records+=("v$name=${(P)name}")
    done
    REPLY=${(pj:\0:)records}
}

omegaterm_send_names() {
    omegaterm_collect_names
    [[ $REPLY == "$omegaterm_known_names" ]] && return
    omegaterm_known_names=$REPLY
    print -rn -- "$REPLY" >| "$omegaterm_folder/names"
    omegaterm_tell names
}

omegaterm_expand_own_prompt() {
    REPLY=
    [[ $PROMPT != "$omegaterm_prompt" ]] && omegaterm_own_prompt=$PROMPT
    [[ -e $omegaterm_folder/shell-prompt ]] && REPLY=${(%%)omegaterm_own_prompt}
}

omegaterm_hide_prompt() {
    omegaterm_message "$1"
    omegaterm_prompt='%{'${REPLY//\%/%%}'%}'
    PROMPT=$omegaterm_prompt
    omegaterm_message unfinished
    PROMPT2='%{'${REPLY//\%/%%}'%}'
    RPROMPT=
    omegaterm_message entered
    POSTEDIT=$REPLY
}

omegaterm_would_open_a_shell() {
    omegaterm_with_a_fresh_call omegaterm_read_call "$@"
}

omegaterm_may_open_a_shell() {
    local filled_in_later='(*[$`]*|[~=]*)' option_that_opens_a_shell=-s
    omegaterm_is_switched_off && return 1
    omegaterm_would_open_a_shell "${(@)@:#$~filled_in_later}" && return
    omegaterm_would_open_a_shell "${(@)@/#%$~filled_in_later/$option_that_opens_a_shell}"
}

omegaterm_most_calls_to_check=20

omegaterm_has_too_many_calls_to_check() {
    local -a calls
    calls=(${(M)@:#(sudo|su)})
    (( $#calls > omegaterm_most_calls_to_check ))
}

omegaterm_only_runs_other_programs_as_a_user() {
    emulate -L zsh
    local start other_program='' end_of_call='([0-9]|)[<>]*|[;|&(){}]*'
    local -a written_words words call
    written_words=(${(z)1})
    words=("${(@Q)written_words}")
    omegaterm_has_too_many_calls_to_check "${(@)words}" && return 1
    while start=${words[(I)(sudo|su)]} && (( start )); do
        call=("${(@)words[start,-1]}")
        call=("${(@)call[1,${call[(i)$~end_of_call]}-1]}")
        words=("${(@)words[1,start-1]}")
        omegaterm_may_open_a_shell "${(@)call}" && return 1
        (( $#call == 1 )) || other_program=$call[2]
    done
    [[ -n $other_program ]]
}

omegaterm_set_functions_aside_for() {
    emulate -L zsh
    local name
    omegaterm_only_runs_other_programs_as_a_user "$1" || return 0
    for name in sudo su; do
        [[ $functions[$name] == *omegaterm_run_sudo_or_su* ]] || continue
        disable -f $name
        omegaterm_functions_set_aside+=($name)
    done
}

omegaterm_bring_back_functions() {
    emulate -L zsh
    (( $#omegaterm_functions_set_aside )) || return 0
    enable -f $omegaterm_functions_set_aside 2>/dev/null || :
    omegaterm_functions_set_aside=()
}

omegaterm_stay_last() {
    [[ $precmd_functions[-1] == omegaterm_ready ]] && return
    precmd_functions=(${precmd_functions:#omegaterm_ready} omegaterm_ready)
}

omegaterm_ready() {
    local exit_code=$? folder own_prompt
    setopt local_options no_xtrace no_err_exit no_err_return
    omegaterm_bring_back_functions
    omegaterm_send_names
    omegaterm_encode "$PWD"
    folder=$REPLY
    omegaterm_expand_own_prompt
    omegaterm_encode "$REPLY"
    own_prompt=$REPLY
    omegaterm_hide_prompt "ready;$exit_code;$folder;$own_prompt"
    omegaterm_stay_last
    REPLY=
}

omegaterm_running() {
    setopt local_options no_xtrace no_err_exit no_err_return
    # zsh forgets the name and the status of a stopped program that was started by a function.
    omegaterm_set_functions_aside_for "$3"
    omegaterm_tell running
    REPLY=
}

omegaterm_run() {
    BUFFER=$(<"$omegaterm_folder/command")
    zle accept-line
}

omegaterm_bind_run_key() {
    local keymap
    zle -N omegaterm_run
    for keymap in emacs viins vicmd; do
        bindkey -M $keymap '\e[92781~' omegaterm_run
    done
}

typeset -ga omegaterm_functions_set_aside
precmd_functions+=(omegaterm_ready)
preexec_functions+=(omegaterm_running)
setopt interactive_comments
unsetopt prompt_cr prompt_sp
typeset -gH omegaterm_secret omegaterm_prompt PROMPT PROMPT2 PS1 PS2 prompt POSTEDIT
omegaterm_bind_run_key
source "$omegaterm_folder/following.sh"
source "$omegaterm_folder/ssh.sh"
source "$omegaterm_folder/switch-user.sh"
