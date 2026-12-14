
testfile:
  file.managed:
    - name: /tmp/testfile
    - user: root
    - group: root
    - mode: '0700'
    - onchanges:
        - otherfile
    - onchanges_in:
        - anotherfile
    - onchanges_any:
        - yetanotherfile
        - onemorefile
