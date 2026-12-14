
testfile:
  file.managed:
    - name: /tmp/badfile
    - user: root
    - group: root
    - mode: 0700
    - requires:
        - otherfile
    - requires_in:
        - anotherfile
    - requires_any:
        - yetanotherfile
        - onemorefile
