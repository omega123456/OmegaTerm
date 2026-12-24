omegaterm_folder=$OMEGATERM_FOLDER
omegaterm_silences_bash=$OMEGATERM_SILENCES_BASH
omegaterm_start_kind=${OMEGATERM_START_KIND:-login}
unset OMEGATERM_FOLDER OMEGATERM_SILENCES_BASH OMEGATERM_START_KIND

omegaterm_started_as=bash
if [ "${ENV-}" = "$omegaterm_folder/bashrc" ]; then
    omegaterm_started_as=sh
    omegaterm_give_back_env
fi

omegaterm_find_profile_of_bash() {
    for REPLY in ~/.bash_profile ~/.bash_login ~/.profile ~/.bashrc; do
        [ -f "$REPLY" ] && return
    done
    REPLY=/dev/null
}

omegaterm_find_start_file_of_person() {
    REPLY=/dev/null
    case "$omegaterm_started_as $omegaterm_start_kind" in
        'bash login') omegaterm_find_profile_of_bash ;;
        'bash no-login') REPLY=~/.bashrc ;;
        'sh login') REPLY=~/.profile ;;
    esac
    [ -f "$REPLY" ] || REPLY=/dev/null
}

[ "$omegaterm_start_kind" = login ] && [ -f /etc/profile ] && . /etc/profile
omegaterm_find_start_file_of_person
. "$REPLY"
if [ "$omegaterm_started_as" = sh ]; then
    omegaterm_find_env_file
    . "$REPLY"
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

omegaterm_tell() {
    local secret
    IFS= read -r secret <"$omegaterm_folder/secret"
    printf '\e]9278;%s;%s\a' "$secret" "$1"
}

omegaterm_print_names() {
    local name
    while IFS= read -r name; do
        case $name in omegaterm_*) continue ;; esac
        printf 'n%s\0' "$name"
    done <"$omegaterm_folder/command-names"
    while IFS= read -r name; do
        printf 'v%s=%s\0' "$name" "${!name-}"
    done <"$omegaterm_folder/variable-names"
}

omegaterm_send_names() {
    { compgen -a; compgen -b; compgen -A function; } >|"$omegaterm_folder/command-names"
    compgen -e >|"$omegaterm_folder/variable-names"
    omegaterm_print_names >|"$omegaterm_folder/names"
    omegaterm_tell names
}

omegaterm_is_bash_4_4() {
    ((BASH_VERSINFO[0] > 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] >= 4)))
}

omegaterm_expand_own_prompt() {
    REPLY=
    [ "$PS1" = "$omegaterm_prompt" ] || omegaterm_own_prompt=$PS1
    [ -e "$omegaterm_folder/shell-prompt" ] && omegaterm_is_bash_4_4 || return 0
    eval 'REPLY=${omegaterm_own_prompt@P}'
}

omegaterm_hide_prompt() {
    shopt -s promptvars
    PS1=$omegaterm_prompt
    PS2='\[$(omegaterm_tell unfinished 2>/dev/null)\]'
}

omegaterm_remember_statuses() {
    omegaterm_exit_code=$? omegaterm_pipe_statuses=("${PIPESTATUS[@]}")
    return $omegaterm_exit_code
}

omegaterm_command_starts() {
    omegaterm_tell running
    return $omegaterm_exit_code
}

omegaterm_repeat_pipeline() {
    printf -v REPLY ' | (exit %s)' "${omegaterm_pipe_statuses[@]}"
    REPLY=${REPLY# | }
}

omegaterm_steps_before_command() {
    local forgive= steps='omegaterm_last_argument=$_; trap - DEBUG; omegaterm_command_starts "$omegaterm_last_argument"'
    [ "$omegaterm_exit_code" = 0 ] || forgive=' && :'
    steps+=$forgive
    if [ ${#omegaterm_pipe_statuses[@]} -gt 1 ]; then
        omegaterm_repeat_pipeline
        steps+="; $REPLY$forgive"
    fi
    REPLY="{ $steps; } 2>/dev/null"
}

omegaterm_has_free_debug_trap() {
    ! shopt -q extdebug && [ -z "$(trap -p DEBUG)" ]
}

omegaterm_watch_for_command() {
    omegaterm_is_bash_4_4 && return
    omegaterm_has_free_debug_trap || return
    omegaterm_steps_before_command
    trap "$REPLY" DEBUG
}

omegaterm_forget_silencing() {
    [ -z "$omegaterm_silences_bash" ] || unset BASH_SILENCE_DEPRECATION_WARNING
    omegaterm_silences_bash=
}

omegaterm_ready() {
    local folder
    omegaterm_forget_silencing
    omegaterm_send_names
    omegaterm_encode "$PWD"
    folder=$REPLY
    omegaterm_expand_own_prompt
    omegaterm_encode "$REPLY"
    omegaterm_ready_message="ready;$omegaterm_exit_code;$folder;$REPLY"
    omegaterm_hide_prompt
    omegaterm_watch_for_command
}

omegaterm_install() {
    local first='{ omegaterm_remember_statuses; } 2>/dev/null && :'
    local last='{ omegaterm_ready; } 2>/dev/null || :'
    omegaterm_own_prompt=
    omegaterm_prompt='\[$(omegaterm_tell "$omegaterm_ready_message" 2>/dev/null)\]'
    omegaterm_is_bash_4_4 && PS0='$(omegaterm_tell running 2>/dev/null)'$PS0
    bind 'set horizontal-scroll-mode on'
    if [[ $(declare -p PROMPT_COMMAND 2>/dev/null) == 'declare -a'* ]]; then
        PROMPT_COMMAND=("$first" "${PROMPT_COMMAND[@]}" "$last")
        return
    fi
    PROMPT_COMMAND="$first${PROMPT_COMMAND:+; $PROMPT_COMMAND}; $last"
}

omegaterm_install
. "$omegaterm_folder/following.sh"
. "$omegaterm_folder/ssh.sh"
. "$omegaterm_folder/switch-user.sh"
