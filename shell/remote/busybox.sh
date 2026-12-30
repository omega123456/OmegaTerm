omegaterm_busybox=yes
omegaterm_sequence=0
omegaterm_parts=
omegaterm_previous=0
omegaterm_interrupted_status=130
omegaterm_token_length=32
omegaterm_tool_path=$OMEGATERM_TOOL_PATH
unset OMEGATERM_TOOL_PATH

omegaterm_tool() {
    local IFS=: directory program=$1
    shift
    for directory in $omegaterm_tool_path; do
        case $directory in
            /*) [ -x "$directory/$program" ] || continue ;;
            *) continue ;;
        esac
        "$directory/$program" "$@"
        return
    done
    return 1
}

omegaterm_plain_prompt() {
    unset PS1
    PS1='$ '
}

omegaterm_new_token() {
    token=$(omegaterm_tool hexdump -v -n 16 -e '1/1 "%02x"' /dev/urandom) || return 1
    [ ${#token} -eq "$omegaterm_token_length" ]
}

omegaterm_receipt() {
    local token
    omegaterm_new_token || { omegaterm_plain_prompt; omegaterm_tell plain; return 1; }
    PS1='\[\033]9278;'$token';receipt\007\]$ '
    omegaterm_tell "expect;$omegaterm_sequence;$token;$1"
    omegaterm_sequence=$((omegaterm_sequence + 1))
}

omegaterm_result() {
    local REPLY
    omegaterm_previous=$1
    (omegaterm_report_at_prompt)
    omegaterm_encode_word "$PWD"
    omegaterm_receipt "ready;$1;$REPLY;"
    return "$1"
}

omegaterm_interrupt() {
    local process rest
    read -r process rest </proc/self/stat || return
    [ "$process" = "$$" ] || return
    trap '' INT
    omegaterm_result "$omegaterm_interrupted_status" >/dev/tty 2>/dev/null || :
    trap - INT
    kill -INT "$$"
}

omegaterm_current_interrupt() {
    local traps
    traps=$(trap)$omegaterm_line_break
    case $traps in
        *" INT$omegaterm_line_break"* | *" SIGINT$omegaterm_line_break"*) REPLY=$traps ;;
        *) REPLY= ;;
    esac
}

omegaterm_part() {
    omegaterm_plain_prompt
    omegaterm_parts=$omegaterm_parts$1
    omegaterm_receipt part
    return "$omegaterm_previous"
}

omegaterm_cancel() {
    omegaterm_plain_prompt
    omegaterm_parts=
    omegaterm_result "$omegaterm_interrupted_status"
}

omegaterm_query() {
    local REPLY
    omegaterm_plain_prompt
    omegaterm_answer "$1"
    omegaterm_receipt answered
    return "$omegaterm_previous"
}

omegaterm_try_command() {
    local REPLY token
    omegaterm_plain_prompt
    omegaterm_decode "$omegaterm_parts$1"
    omegaterm_parts=
    omegaterm_command=${REPLY#r}
    if omegaterm_is_unfinished "$omegaterm_command"; then
        omegaterm_receipt unfinished
        return 1
    fi
    omegaterm_check_syntax "$omegaterm_command" >/dev/tty || {
        omegaterm_result "$?"
        return 1
    }
    omegaterm_new_token || { omegaterm_tell plain; return 1; }
    omegaterm_tell "on-error;$omegaterm_sequence;$token"
    PS1='\[\033]9278;'$token';aborted\007\]$ '
    omegaterm_current_interrupt
    [ -n "$REPLY" ] || trap 'omegaterm_interrupt 2>/dev/null' INT
    return 0
}

omegaterm_before_eval() {
    return "$omegaterm_previous"
}

omegaterm_after_eval() {
    local result=$? REPLY
    omegaterm_current_interrupt
    case $REPLY in
        *'omegaterm_interrupt 2>/dev/null'*)
            trap '' INT
            omegaterm_result "$result" || :
            trap - INT
            return "$result" ;;
    esac
    omegaterm_result "$result"
}
