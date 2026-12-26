on run arguments
    set shellCommand to "/bin/sh -c"
    repeat with argument in arguments
        set shellCommand to shellCommand & " " & quoted form of argument
    end repeat
    do shell script shellCommand with administrator privileges
end run
