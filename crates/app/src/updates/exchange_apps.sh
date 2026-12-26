set -eu
PATH=/usr/bin:/bin:/usr/sbin:/sbin

installed_app="$1"
new_app="$2"
needed_signature="$3"
temporary_folder="$4"

owner="$(stat -f %u:%g "$installed_app")"
closed_folder="$(mktemp -d "$temporary_folder/omegaterm-update.XXXXXXXX")"
checked_app="$closed_folder/checked.app"
old_app="$closed_folder/old.app"
is_old_app_moved_out=""
is_exchange_finished=""

can_old_app_be_put_back() {
    [ -n "$is_old_app_moved_out" ] || [ ! -e "$installed_app" ]
}

put_old_app_back() {
    can_old_app_be_put_back && rm -rf "$installed_app" && mv "$old_app" "$installed_app" && return
    echo "The installed app may be missing or damaged. The old version is in $old_app" >&2
    return 1
}

is_old_app_needed() {
    [ -z "$is_exchange_finished" ] && [ -e "$old_app" ]
}

leave_a_working_app() {
    if is_old_app_needed; then
        put_old_app_back || return
    fi
    rm -rf "$closed_folder"
}

is_checked_app_in_place() {
    [ ! -e "$installed_app/checked.app" ]
}

refuse_links_and_special_files() {
    unexpected="$(find "$checked_app" ! -type f ! -type d)"
    [ -z "$unexpected" ] && return
    echo "The new version holds more than files and folders: $unexpected" >&2
    return 1
}

trap leave_a_working_app EXIT
trap 'exit 1' HUP INT TERM

cp -RX "$new_app" "$checked_app"
refuse_links_and_special_files
codesign --verify --deep --strict -R="$needed_signature" "$checked_app"
chmod -R u=rwX,go=rX "$checked_app"
chown -Rh "$owner" "$checked_app"
mv "$installed_app" "$old_app"
is_old_app_moved_out=yes
mv "$checked_app" "$installed_app"
is_checked_app_in_place
is_exchange_finished=yes
