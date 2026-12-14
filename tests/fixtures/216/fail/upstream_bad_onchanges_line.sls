
testfile:
  file.managed:
    - name: /tmp/badfile
    - user: root
    - group: root
    - mode: 0700
    - onchange:
        - otherfile
    - onchange_in:
        - anotherfile
    - onchange_any:
        - yetanotherfile
        - onemorefile
    - on_change:
        - otherfile
    - on_change_in:
        - anotherfile
    - on_change_any:
        - yetanotherfile
        - onemorefile
    - on_changes:
        - otherfile
    - on_changes_in:
        - anotherfile
    - on_changes_any:
        - yetanotherfile
        - onemorefile
