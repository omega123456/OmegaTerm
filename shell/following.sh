omegaterm_longest_wait_for_answer=3
omegaterm_highest_status_of_a_program=128
omegaterm_letters_in_a_number=32

omegaterm_is_descriptor_9_taken() {
    true >&9
}

omegaterm_is_at_a_terminal() {
    [ -t 0 ] && [ -t 1 ]
}

omegaterm_takes_assignments_from_arguments() {
    [ -n "${BASH_VERSION-}" ] || return 1
    case $- in
        *k*) return 0 ;;
    esac
    return 1
}

omegaterm_make_number() {
    omegaterm_number=$(command od -An -v -N16 -tx1 /dev/urandom | command tr -dc 0-9a-f)
    [ ${#omegaterm_number} -eq $omegaterm_letters_in_a_number ]
}

omegaterm_read_start() {
    local line='' start=''
    while IFS= read -r line; do
        start=$start$line
    done <"$omegaterm_folder/ssh-start"
    REPLY=$start
    [ -n "$REPLY" ]
}

omegaterm_make_start() {
    local escape bell
    escape=$(printf '\033')
    bell=$(printf '\007')
    omegaterm_read_start || return 1
    REPLY=${REPLY/ESCAPE/$escape}
    REPLY=${REPLY/BELL/$bell}
    REPLY=${REPLY/NUMBER/$1}
}

omegaterm_announce() {
    local value message="$1;$omegaterm_number"
    shift
    for value in "$@"; do
        omegaterm_encode "$value"
        message="$message;$REPLY"
    done
    omegaterm_tell "$message"
}

omegaterm_report_end() {
    omegaterm_tell "disconnected;$omegaterm_number;$omegaterm_status"
}

omegaterm_read_answer() {
    local line='' early='' answer=''
    while [ -z "$answer" ] && IFS= read -r -t $omegaterm_longest_wait_for_answer line; do
        case $line in
            *omegaterm-again) answer=again ;;
            *omegaterm-done) answer=done ;;
            *) early=$early$line$1 ;;
        esac
    done
    [ -z "$answer" ] || early=$early${line%omegaterm-$answer}
    if [ -n "$early" ]; then
        omegaterm_encode "$early"
        omegaterm_tell "typed;$REPLY"
    fi
    [ "$answer" = again ]
}

omegaterm_ask_whether_to_start_again() (
    line_break=$'\n'
    trap '' INT
    earlier_mode=$(command stty -g)
    command stty -echo
    omegaterm_report_end
    omegaterm_read_answer "$line_break"
    answer=$?
    command stty "$earlier_mode"
    exit $answer
)

omegaterm_may_be_a_refused_start() {
    [ $omegaterm_status -ge "$1" ] && [ $omegaterm_status -le $omegaterm_highest_status_of_a_program ]
}

omegaterm_must_start_again() {
    if omegaterm_may_be_a_refused_start "$1"; then
        omegaterm_ask_whether_to_start_again
        return
    fi
    omegaterm_report_end
    return 1
}
