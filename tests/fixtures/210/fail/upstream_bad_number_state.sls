
# Unquoted octal values with leading zero's.
testdirectory:
  file.recurse:
    - name: /tmp/directory
    - file_mode: 00
    - dir_mode: 0700

# Unquoted octal values with leading zero's followed by a YAML of Jinja
# comment.
testdirectory:
  file.recurse:
    - name: /tmp/directory
    - file_mode: 00 # COMMENT
    - dir_mode:0700{# JINJA COMMENT #}
