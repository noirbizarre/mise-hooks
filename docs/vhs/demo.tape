# Run `mise run demo`: demo.sh prepares the repository that this tape uses.
Output docs/images/demo.gif

Require git
Require mh
Require mise

Set Shell "bash"
Set FontFamily "JetBrains Mono"
Set FontSize 20
Set Width 1100
Set Height 680
Set Padding 20
Set Theme "Catppuccin Mocha"
Set TypingSpeed 45ms
Set Framerate 15
Env PS1 "❯ "
Env HISTFILE "/dev/null"
Env LC_ALL "C.UTF-8"

Hide
Type `cd "$DEMO_REPO"; clear`
Enter
Wait /❯$/
Show
Sleep 500ms

Type "cat mise.toml"
Enter
Wait /❯$/
Sleep 4s

Type "clear"
Enter
Type "mh list"
Enter
Wait /❯$/
Sleep 3s

Type "mh install"
Enter
Wait /❯$/
Sleep 3s

# The staged file has an unused import.
Type "clear"
Enter
Type "git commit -am 'Say good morning'"
Enter
Wait+Screen@30s /task failed/
Wait /❯$/
Sleep 5s

Type "clear"
Enter
Type "sed -i '1,3d' src/greeting.py  # remove the import"
Enter
Wait /❯$/
Type "git commit -am 'Say good morning'"
Enter
Wait+Screen@30s /1 file changed/
Wait /❯$/
Sleep 5s
