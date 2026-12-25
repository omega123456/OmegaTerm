omegaterm_folder=$OMEGATERM_FOLDER
omegaterm_shell=$OMEGATERM_SHELL
omegaterm_start_kind=${OMEGATERM_START_KIND:-login}
unset OMEGATERM_FOLDER OMEGATERM_SHELL OMEGATERM_START_KIND
omegaterm_give_back_env
omegaterm_status_after_hang_up=129

omegaterm_remove_folder_at_end() {
    trap omegaterm_remove_folder EXIT
    trap 'exit $omegaterm_status_after_hang_up' HUP
}

[ -z "$omegaterm_removes_folder" ] || omegaterm_remove_folder_at_end
[ "$omegaterm_start_kind" = login ] && [ -f /etc/profile ] && command . /etc/profile
[ "$omegaterm_start_kind" = login ] && [ -f ~/.profile ] && command . ~/.profile
omegaterm_find_env_file
command . "$REPLY"

omegaterm_line_break='
'

omegaterm_tell() {
    local secret
    IFS= read -r secret <"$omegaterm_folder/secret"
    printf '\033]9278;%s;%s\007' "$secret" "$1"
}

omegaterm_encode() {
    local LC_ALL=C rest="$1" character encoded=
    while [ -n "$rest" ]; do
        character=${rest%"${rest#?}"}
        rest=${rest#?}
        case $character in
            [A-Za-z0-9_./-]) ;;
            *) character=$(printf '%%%02X' "'$character") ;;
        esac
        encoded=$encoded$character
    done
    REPLY=$encoded
}

omegaterm_decode() {
    REPLY=$(printf '%bx' "$1")
    REPLY=${REPLY%x}
}

omegaterm_read_file() {
    REPLY=$(command cat "$1")
}

omegaterm_list_builtins() {
    local name
    for name in . : '[' alias bg break cd chdir command continue echo eval exec exit export \
        false fc fg getopts hash help history jobs kill let local printf pwd read readonly \
        return set shift source test times trap true type ulimit umask unalias unset wait; do
        command -v "$name" >/dev/null && printf '%s\n' "$name"
    done
}

omegaterm_list_aliases() {
    local line name
    alias | while IFS= read -r line; do
        name=${line%%=*}
        name=${name#\'}
        alias "$name" >/dev/null && printf '%s\n' "$name"
    done
}

omegaterm_restore_typing_mode() {
    command stty echo icanon icrnl isig opost
}

omegaterm_report_at_prompt() {
    local LC_ALL=C
    set +f
    omegaterm_restore_typing_mode
    omegaterm_report_place
    omegaterm_encode_word "$PWD"
    omegaterm_tell "ready;$omegaterm_exit_code;$REPLY;"
    omegaterm_report_commands "$(omegaterm_list_aliases)$omegaterm_line_break$omegaterm_builtins"
    omegaterm_report_programs
}

omegaterm_list_files() (
    LC_ALL=C
    set +f
    omegaterm_tell_files "${1%% *}" "${1#* }"
)

omegaterm_check_syntax() {
    printf '%s\n' "$1" | "$omegaterm_shell" -n 2>&1
}

omegaterm_ends_inside_here_document() {
    omegaterm_check_syntax "$1$omegaterm_line_break)" >/dev/null
}

omegaterm_is_unfinished() {
    case $1 in
        *[!\\]\\) return 0 ;;
    esac
    case $(omegaterm_check_syntax "$1") in
        *'nd of file'* | *nterminated* | *'EOF in'* | *"Missing '}'"*) return 0 ;;
    esac
    omegaterm_ends_inside_here_document "$1"
}

omegaterm_wait_for_interrupt() {
    while read -r REPLY; do
        :
    done
}

omegaterm_prepare_command() {
    omegaterm_command=$1
    omegaterm_is_unfinished "$1" || return 0
    omegaterm_tell unfinished
    omegaterm_wait_for_interrupt
}

omegaterm_answer() {
    local exit_code=$?
    omegaterm_decode "$1"
    case $REPLY in
        r*) omegaterm_prepare_command "${REPLY#r}" ;;
        f*) omegaterm_list_files "${REPLY#f}" ;;
        m*) omegaterm_switch_marker "${REPLY#m}" ;;
        g*) omegaterm_tell_changes "${REPLY#g}" ;;
    esac
    return $exit_code
}

omegaterm_install() {
    omegaterm_builtins=$(omegaterm_list_builtins 2>/dev/null)
    unset PS1 PS2
    PS1='$({ omegaterm_exit_code=$?; omegaterm_report_at_prompt >/dev/tty || :; omegaterm_tell listening; exit $omegaterm_exit_code; } 2>/dev/null)'
    PS2='$({ omegaterm_exit_code=$?; omegaterm_tell unfinished; exit $omegaterm_exit_code; } 2>/dev/null)'
}

omegaterm_install
