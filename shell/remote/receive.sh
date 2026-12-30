unset IFS
set +f

start_kind=${2:-login}
status_after_hang_up=129
status_after_termination=143

omegaterm_report() {
    printf '\033]9278;%s;%s\007' "$secret" "$1"
}

omegaterm_store_files() {
    while IFS= read -r line; do
        case $line in
            omegaterm-end) return ;;
            'omegaterm-file '*) exec 3>"$folder/${line#omegaterm-file }" ;;
            *) printf '%s\n' "$line" >&3 ;;
        esac
    done
    exit 1
}

omegaterm_is_own_folder() {
    [ ! -L "$1" ] && [ -d "$1" ] && [ -O "$1" ]
}

omegaterm_remove_start_file() {
    IFS= read -r start_folder <"$folder/start-folder" || return
    case ${start_folder#/tmp/omegaterm-start.} in
        "$start_folder" | */*) return ;;
    esac
    omegaterm_is_own_folder "$start_folder" || return
    rm -f "$start_folder/start"
    rmdir "$start_folder"
}

omegaterm_remove_folders() {
    omegaterm_remove_start_file
    rm -rf "$folder"
}

omegaterm_clean_up() {
    trap - EXIT
    exec 2>/dev/null
    omegaterm_remove_folders </dev/null >/dev/null &
    wait $!
}

omegaterm_leave() {
    omegaterm_clean_up
    exit "$1"
}

omegaterm_make_folder() {
    usual_mask=$(umask)
    umask 077
    case $kind in
        busybox) busybox_folder || exit 1 ;;
        *) folder=$(mktemp -d "$temporary_folder/omegaterm.XXXXXX") || exit 1 ;;
    esac
    trap omegaterm_clean_up EXIT
    trap 'omegaterm_leave $status_after_hang_up' HUP
    trap 'omegaterm_leave $status_after_termination' TERM
    trap : INT QUIT
    omegaterm_store_files
    printf '%s\n' "$secret" >"$folder/secret"
    : >"$folder/known-commands"
    : >"$folder/known-programs"
    exec 3>&-
    umask "$usual_mask"
}

omegaterm_go_to_folder() {
    [ -n "$wanted_folder" ] || return 0
    cd
    cd -- "$(printf %b "$wanted_folder")"
}

omegaterm_show_welcome_text() {
    [ -n "$is_other_user" ] || [ -e "$HOME/.hushlogin" ] || cat /run/motd.dynamic /etc/motd
}

omegaterm_begin_session() {
    omegaterm_go_to_folder 2>/dev/null
    stty echo
    omegaterm_report "early;$(IFS=; set -f; encode "$early")"
    omegaterm_show_welcome_text 2>/dev/null
}

omegaterm_is_stopped() {
    jobs >"$folder/stopped"
    [ -s "$folder/stopped" ]
}

omegaterm_hide_messages_about_stopped_shells() {
    exec 4>&2
    # bash finds its terminal through the error output, and stays silent about stopped shells.
    [ -n "${BASH_VERSION-}" ] || exec 2>/dev/null
}

omegaterm_run_and_watch() {
    omegaterm_hide_messages_about_stopped_shells
    set -m
    "$@" 2>&4 4>&-
    exit_code=$?
    while omegaterm_is_stopped; do
        kill -STOP $$
        fg >/dev/null 2>&1
        exit_code=$?
    done
    omegaterm_leave $exit_code
}

omegaterm_become_shell() {
    export OMEGATERM_REMOVES_FOLDER=yes
    exec "$@"
}

omegaterm_run_shell() {
    export OMEGATERM_FOLDER="$folder"
    [ -n "$is_other_user" ] || omegaterm_become_shell "$@"
    omegaterm_run_and_watch "$@"
}

omegaterm_silence_bash() {
    [ -z "${BASH_SILENCE_DEPRECATION_WARNING+set}" ] || return 0
    export BASH_SILENCE_DEPRECATION_WARNING=1 OMEGATERM_SILENCES_BASH=1
}

omegaterm_run_sh() {
    [ -z "${ENV+set}" ] || export OMEGATERM_USER_ENV="$ENV"
    export ENV="$folder/$1"
    if [ "$kind" = busybox ] && [ "$start_kind" = login ]; then
        omegaterm_run_shell "$shell" -il
        return
    fi
    omegaterm_run_shell "$shell" -i
}

omegaterm_run_bash() {
    omegaterm_silence_bash
    export OMEGATERM_START_KIND="$start_kind"
    case ${shell##*/} in
        bash) omegaterm_run_shell "$shell" --rcfile "$folder/bashrc" -i ;;
        *) omegaterm_run_sh bashrc ;;
    esac
}

omegaterm_run_simple_sh() {
    if [ "$kind" = busybox ]; then
        export OMEGATERM_TOOL_PATH="$PATH" HISTFILE="$folder/history"
    fi
    export OMEGATERM_SHELL="$shell" OMEGATERM_START_KIND="$start_kind"
    omegaterm_run_sh shrc
}

omegaterm_run_zsh() {
    [ -z "${ZDOTDIR-}" ] || export OMEGATERM_USER_ZDOTDIR="$ZDOTDIR"
    export OMEGATERM_SECRET="$secret" ZDOTDIR="$folder"
    case $start_kind in
        login) omegaterm_run_shell "$shell" -l ;;
        *) omegaterm_run_shell "$shell" -i ;;
    esac
}

omegaterm_become_shell_without_hooks() {
    receive omegaterm-end
    omegaterm_begin_session
    case $start_kind in
        login) exec "$shell" -l ;;
        *) exec "$shell" ;;
    esac
}

shell=${shell:-/bin/sh}
[ -n "$is_other_user" ] || export SHELL="$shell"
case $kind in
    other*) omegaterm_become_shell_without_hooks ;;
esac
omegaterm_make_folder
omegaterm_begin_session
case $kind in
    zsh) omegaterm_run_zsh ;;
    sh | busybox) omegaterm_run_simple_sh ;;
    *) omegaterm_run_bash ;;
esac
