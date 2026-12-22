omegaterm_folder=$OMEGATERM_FOLDER
omegaterm_secret=$OMEGATERM_SECRET
unset OMEGATERM_FOLDER OMEGATERM_SECRET

[ -f /etc/profile ] && . /etc/profile
if [ -f ~/.bash_profile ]; then
    . ~/.bash_profile
elif [ -f ~/.bash_login ]; then
    . ~/.bash_login
elif [ -f ~/.profile ]; then
    . ~/.profile
elif [ -f ~/.bashrc ]; then
    . ~/.bashrc
fi

omegaterm_encode() {
    local LC_ALL=C text=$1 position character encoded=
    for ((position = 0; position < ${#text}; position++)); do
        character=${text:position:1}
        case $character in
            [A-Za-z0-9_./-]) encoded+=$character ;;
            *)
                printf -v character '%02X' "'$character"
                encoded+=%${character: -2}
                ;;
        esac
    done
    REPLY=$encoded
}

omegaterm_message() {
    REPLY="\e]9278;$omegaterm_secret;$1\a"
}

omegaterm_print_names() {
    local name
    while IFS= read -r name; do
        case $name in omegaterm_*) continue ;; esac
        printf 'n%s\0' "$name"
    done <"$omegaterm_folder/command-names"
    while IFS= read -r name; do
        printf 'v%s=%s\0' "$name" "${!name}"
    done <"$omegaterm_folder/variable-names"
}

omegaterm_send_names() {
    { compgen -a; compgen -b; compgen -A function; } >|"$omegaterm_folder/command-names"
    compgen -e >|"$omegaterm_folder/variable-names"
    omegaterm_print_names >|"$omegaterm_folder/names"
    omegaterm_message names
    printf "$REPLY"
}

omegaterm_can_expand_prompts() {
    ((BASH_VERSINFO[0] > 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] >= 4)))
}

omegaterm_expand_own_prompt() {
    REPLY=
    [ "$PS1" != "$omegaterm_prompt" ] && omegaterm_own_prompt=$PS1
    [ -e "$omegaterm_folder/shell-prompt" ] && omegaterm_can_expand_prompts || return 0
    eval 'REPLY=${omegaterm_own_prompt@P}'
}

omegaterm_hide_prompt() {
    omegaterm_message "$1"
    omegaterm_prompt="\[$REPLY\]"
    PS1=$omegaterm_prompt
    omegaterm_message unfinished
    PS2="\[$REPLY\]"
}

omegaterm_remember_status() {
    omegaterm_exit_code=$?
    return $omegaterm_exit_code
}

omegaterm_forget_silencing() {
    [ -n "$OMEGATERM_SILENCES_BASH" ] && unset BASH_SILENCE_DEPRECATION_WARNING OMEGATERM_SILENCES_BASH
}

omegaterm_ready() {
    local folder
    omegaterm_forget_silencing
    omegaterm_send_names
    omegaterm_encode "$PWD"
    folder=$REPLY
    omegaterm_expand_own_prompt
    omegaterm_encode "$REPLY"
    omegaterm_hide_prompt "ready;$omegaterm_exit_code;$folder;$REPLY"
    return $omegaterm_exit_code
}

omegaterm_install() {
    bind 'set horizontal-scroll-mode on'
    if [[ $(declare -p PROMPT_COMMAND 2>/dev/null) == 'declare -a'* ]]; then
        PROMPT_COMMAND=(omegaterm_remember_status "${PROMPT_COMMAND[@]}" omegaterm_ready)
        return
    fi
    PROMPT_COMMAND="omegaterm_remember_status${PROMPT_COMMAND:+; $PROMPT_COMMAND}; omegaterm_ready"
}

omegaterm_install
