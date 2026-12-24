unset IFS
set +f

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

omegaterm_make_folder() {
    usual_mask=$(umask)
    umask 077
    folder=$(mktemp -d "${TMPDIR:-/tmp}/omegaterm.XXXXXX") || exit 1
    trap 'rm -rf "$folder"' EXIT
    trap 'exit 129' HUP
    trap 'exit 143' TERM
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
    [ -e "$HOME/.hushlogin" ] || cat /run/motd.dynamic /etc/motd
}

omegaterm_begin_session() {
    omegaterm_go_to_folder 2>/dev/null
    stty echo
    omegaterm_report "early;$(IFS=; set -f; encode "$early")"
    omegaterm_show_welcome_text 2>/dev/null
}

omegaterm_silence_bash() {
    [ -z "${BASH_SILENCE_DEPRECATION_WARNING+set}" ] || return 0
    export BASH_SILENCE_DEPRECATION_WARNING=1 OMEGATERM_SILENCES_BASH=1
}

omegaterm_start_bash() {
    omegaterm_silence_bash
    OMEGATERM_FOLDER=$folder exec "$shell" --rcfile "$folder/bashrc" -i
}

omegaterm_start_zsh() {
    [ -z "${ZDOTDIR-}" ] || export OMEGATERM_USER_ZDOTDIR="$ZDOTDIR"
    OMEGATERM_FOLDER=$folder OMEGATERM_SECRET=$secret ZDOTDIR=$folder exec "$shell" -l
}

shell=${shell:-/bin/sh}
export SHELL="$shell"
case $kind in
    other)
        receive omegaterm-end
        omegaterm_begin_session
        exec "$shell" -l
        ;;
    zsh)
        omegaterm_make_folder
        omegaterm_begin_session
        omegaterm_start_zsh
        ;;
    *)
        omegaterm_make_folder
        omegaterm_begin_session
        omegaterm_start_bash
        ;;
esac
exit
