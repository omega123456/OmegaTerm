omegaterm_carriage_return=$(printf '\r')
omegaterm_line_feed='
'
omegaterm_longest_part=4000
omegaterm_most_files=200
omegaterm_removes_folder=${OMEGATERM_REMOVES_FOLDER-}
unset OMEGATERM_REMOVES_FOLDER

omegaterm_give_back_env() {
    unset ENV
    [ -z "${OMEGATERM_USER_ENV+set}" ] || export ENV="$OMEGATERM_USER_ENV"
    unset OMEGATERM_USER_ENV
}

omegaterm_find_env_file() {
    REPLY=
    [ -z "${ENV-}" ] || eval "REPLY=\"$ENV\""
    [ -f "$REPLY" ] || REPLY=/dev/null
}

omegaterm_remove_folder() {
    [ -n "${omegaterm_folder-}" ] || return 0
    if [ -n "${omegaterm_busybox-}" ]; then
        omegaterm_tool rm -rf "$omegaterm_folder"
        return
    fi
    command rm -rf "$omegaterm_folder"
}

omegaterm_encode_word() {
    case $1 in
        *[!A-Za-z0-9_./-]*) omegaterm_encode "$1" ;;
        *) REPLY=$1 ;;
    esac
}

omegaterm_send_part() {
    omegaterm_tell "names;$omegaterm_list;$omegaterm_part;$1$omegaterm_words"
    omegaterm_part=$((omegaterm_part + 1))
    omegaterm_words=
}

omegaterm_begin_list() {
    omegaterm_list=$1
    omegaterm_part=1
    omegaterm_words=
}

omegaterm_add_name() {
    local word
    omegaterm_encode_word "$1"
    word=$REPLY
    [ $((${#omegaterm_words} + ${#word})) -lt $omegaterm_longest_part ] || omegaterm_send_part more
    omegaterm_words="$omegaterm_words;$word"
}

omegaterm_end_list() {
    omegaterm_send_part last
}

omegaterm_report_commands() {
    local name
    local list="$omegaterm_folder/known-commands"
    omegaterm_read_file "$list"
    [ "$REPLY" != "$1" ] || return 0
    printf '%s\n' "$1" >|"$list"
    omegaterm_begin_list commands
    while IFS= read -r name; do
        case $name in
            omegaterm_*) ;;
            *) omegaterm_add_name "$name" ;;
        esac
    done <"$list"
    omegaterm_end_list
}

omegaterm_is_on_windows_drive() {
    case $1 in
        /mnt/[a-z] | /mnt/[a-z]/*) return 0 ;;
    esac
    return 1
}

omegaterm_has_new_programs() {
    omegaterm_is_on_windows_drive "$1" && return 1
    [ -d "$1" ] && ! [ "$omegaterm_folder/known-programs" -nt "$1" ]
}

omegaterm_knows_programs() {
    local folder known_path=
    local list="$omegaterm_folder/known-programs" rest="$PATH:"
    IFS= read -r known_path <"$list"
    [ "$known_path" = "$PATH" ] || return 1
    while [ -n "$rest" ]; do
        folder=${rest%%:*}
        rest=${rest#*:}
        omegaterm_has_new_programs "$folder" && return 1
    done
    return 0
}

omegaterm_is_same_as_earlier_folder() {
    local folder earlier="$2"
    while [ -n "$earlier" ]; do
        folder=${earlier%%:*}
        earlier=${earlier#*:}
        [ "$1" -ef "$folder" ] && return 0
    done
    return 1
}

omegaterm_add_windows_programs() {
    local file
    for file in "$1"/*; do
        file=${file##*/}
        case $file in
            *.[eE][xX][eE]) omegaterm_add_name "$file" ;;
            '*' | *.*) ;;
            *) omegaterm_add_name "$file" ;;
        esac
    done
}

omegaterm_add_programs() {
    local file
    for file in "$1"/*; do
        [ -x "$file" ] && [ ! -d "$file" ] && omegaterm_add_name "${file##*/}"
    done
}

omegaterm_report_programs() {
    local folder earlier= rest="$PATH:"
    omegaterm_knows_programs && return
    printf '%s\n' "$PATH" >|"$omegaterm_folder/known-programs"
    omegaterm_begin_list programs
    while [ -n "$rest" ]; do
        folder=${rest%%:*}
        rest=${rest#*:}
        [ -n "$folder" ] || continue
        if omegaterm_is_on_windows_drive "$folder"; then
            omegaterm_add_windows_programs "$folder"
            continue
        fi
        omegaterm_is_same_as_earlier_folder "$folder" "$earlier" && continue
        omegaterm_add_programs "$folder"
        earlier=$earlier$folder:
    done
    omegaterm_end_list
}

omegaterm_exists() {
    [ -e "$1" ] || [ -L "$1" ]
}

omegaterm_tell_files() {
    local file name count=0
    omegaterm_words=
    for file in "$2"*; do
        [ $count -lt $omegaterm_most_files ] || break
        omegaterm_exists "$file" || continue
        name=${file##*/}
        [ -d "$file" ] && name=$name/
        omegaterm_encode_word "$name"
        omegaterm_words="$omegaterm_words;$REPLY"
        count=$((count + 1))
    done
    omegaterm_tell "answer;$1$omegaterm_words"
}

omegaterm_switch_marker() {
    local rest="${1#* }"
    local marker="$omegaterm_folder/${rest#* }"
    case ${rest%% *} in
        on) (umask 077 && : >|"$marker") ;;
        off) rm -f "$marker" ;;
    esac
    omegaterm_tell "answer;${1%% *}"
}

omegaterm_summarise_changes() {
    local start name counts found= state=unknown
    while IFS=' ' read -r start name counts; do
        case $start$name in
            '#branch.ab')
                found=$counts
                state=clean
                ;;
            '#'*) state=clean ;;
            *)
                state=changed
                break
                ;;
        esac
    done
    printf '%s;%s;%s' "$state" "${found%% *}" "${found#* }"
}

omegaterm_holds_no_zero_byte() {
    [ "$(command tr -d '\000' <"$1" | command wc -c)" -eq "$(command wc -c <"$1")" ]
}

omegaterm_read_as_git() {
    omegaterm_holds_no_zero_byte "$1" || return 1
    REPLY=$(command cat -- "$1")
    while :; do
        case $REPLY in
            *"$omegaterm_carriage_return" | *"$omegaterm_line_feed") REPLY=${REPLY%?} ;;
            *) return 0 ;;
        esac
    done
}

omegaterm_resolve() {
    case $1 in
        /*) REPLY=$1 ;;
        *) REPLY=$2/$1 ;;
    esac
}

omegaterm_find_git_as_git_does() {
    omegaterm_git=$omegaterm_repository/.git
    [ -f "$omegaterm_git" ] || return 0
    omegaterm_read_as_git "$omegaterm_git" || return 1
    omegaterm_resolve "${REPLY#gitdir: }" "$omegaterm_repository"
    omegaterm_git=$REPLY
}

omegaterm_settings_name_a_program() {
    [ -e "$1" ] || return 1
    { [ -f "$1" ] && [ -r "$1" ]; } || return 0
    LC_ALL=C command grep -qiE '\[(filter|include)' "$1"
    [ "$?" -ne 1 ]
}

omegaterm_repository_names_a_program() {
    local own="$1" shared="$1"
    if [ -f "$own/commondir" ]; then
        omegaterm_read_as_git "$own/commondir" || return 0
        omegaterm_resolve "$REPLY" "$own"
        shared=$REPLY
    fi
    omegaterm_settings_name_a_program "$shared/config" ||
        omegaterm_settings_name_a_program "$own/config.worktree"
}

omegaterm_names_a_program() {
    omegaterm_find_git_as_git_does || return 0
    omegaterm_repository_names_a_program "$omegaterm_git" && return 0
    [ -e "$omegaterm_repository/HEAD" ] || return 1
    omegaterm_repository_names_a_program "$omegaterm_repository"
}

omegaterm_find_ceiling() {
    local real
    real=$(command sh -c 'cd -P -- "$1" && pwd -P' sh "$omegaterm_repository") || return 1
    REPLY=${real%/*}
    [ -n "$REPLY" ] || REPLY=/
    case $REPLY in
        *:*) return 1 ;;
    esac
}

omegaterm_read_status() {
    GIT_CEILING_DIRECTORIES=$1 GIT_NO_LAZY_FETCH=1 command git --no-optional-locks \
        -c core.fsmonitor=false -c safe.bareRepository=explicit -C "$omegaterm_repository" \
        status --porcelain=v2 --branch --ignore-submodules=dirty </dev/null
}

omegaterm_describe_changes() {
    [ -z "${omegaterm_busybox-}" ] || { printf unknown && return; }
    omegaterm_find_repository || { printf unknown && return; }
    omegaterm_names_a_program && { printf refused && return; }
    omegaterm_find_ceiling || { printf unknown && return; }
    omegaterm_read_status "$REPLY" | omegaterm_summarise_changes
}

omegaterm_tell_changes() {
    local summary
    summary=$(omegaterm_describe_changes)
    omegaterm_tell "answer;$1;$summary"
}

omegaterm_find_git() {
    local pointer=
    omegaterm_git=$1/.git
    [ -f "$omegaterm_git" ] || return 0
    IFS= read -r pointer <"$omegaterm_git"
    pointer=${pointer#gitdir:}
    pointer=${pointer# }
    case $pointer in
        /*) omegaterm_git=$pointer ;;
        *) omegaterm_git=$1/$pointer ;;
    esac
}

omegaterm_read_head() {
    omegaterm_head=
    omegaterm_find_git "$1"
    [ -r "$omegaterm_git/HEAD" ] && IFS= read -r omegaterm_head <"$omegaterm_git/HEAD"
    [ -n "$omegaterm_head" ]
}

omegaterm_find_repository() {
    omegaterm_repository=$PWD
    until omegaterm_read_head "${omegaterm_repository%/}"; do
        case $omegaterm_repository in
            */*[!/]*) omegaterm_repository=${omegaterm_repository%/*} ;;
            *) return 1 ;;
        esac
    done
    omegaterm_repository=${omegaterm_repository:-/}
}

omegaterm_report_place() {
    local repository branch
    if ! omegaterm_find_repository; then
        omegaterm_tell place
        return
    fi
    case $omegaterm_head in
        'ref: refs/heads/'*) branch=${omegaterm_head#ref: refs/heads/} ;;
        'ref: '*) branch=${omegaterm_head#ref: } ;;
        *) branch=${omegaterm_head%"${omegaterm_head#???????}"} ;;
    esac
    omegaterm_encode_word "$omegaterm_repository"
    repository=$REPLY
    omegaterm_encode_word "$branch"
    omegaterm_tell "place;$repository;$REPLY"
}
