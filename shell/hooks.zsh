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
    omegaterm_message $1
    print -rn -- $REPLY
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
    [[ $REPLY == $omegaterm_known_names ]] && return
    omegaterm_known_names=$REPLY
    print -rn -- $REPLY >| $omegaterm_folder/names
    omegaterm_tell names
}

omegaterm_expand_own_prompt() {
    REPLY=
    [[ $PROMPT != $omegaterm_prompt ]] && omegaterm_own_prompt=$PROMPT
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

omegaterm_stay_last() {
    [[ $precmd_functions[-1] == omegaterm_ready ]] && return
    precmd_functions=(${precmd_functions:#omegaterm_ready} omegaterm_ready)
}

omegaterm_ready() {
    local exit_code=$? folder own_prompt
    setopt local_options no_xtrace no_err_exit no_err_return
    omegaterm_send_names
    omegaterm_encode $PWD
    folder=$REPLY
    omegaterm_expand_own_prompt
    omegaterm_encode $REPLY
    own_prompt=$REPLY
    omegaterm_hide_prompt "ready;$exit_code;$folder;$own_prompt"
    omegaterm_stay_last
    REPLY=
}

omegaterm_running() {
    setopt local_options no_xtrace no_err_exit no_err_return
    omegaterm_tell running
    REPLY=
}

omegaterm_run() {
    BUFFER=$(<$omegaterm_folder/command)
    zle accept-line
}

omegaterm_bind_run_key() {
    local keymap
    zle -N omegaterm_run
    for keymap in emacs viins vicmd; do
        bindkey -M $keymap '\e[92781~' omegaterm_run
    done
}

precmd_functions+=(omegaterm_ready)
preexec_functions+=(omegaterm_running)
setopt interactive_comments
unsetopt prompt_cr prompt_sp
typeset -gH omegaterm_secret omegaterm_prompt PROMPT PROMPT2 PS1 PS2 prompt POSTEDIT
omegaterm_bind_run_key
source $omegaterm_folder/ssh.sh
