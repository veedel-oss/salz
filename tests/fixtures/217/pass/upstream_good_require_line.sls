
testfile:
  file.managed:
    - name: /tmp/testfile
    - user: root
    - group: root
    - mode: '0700'
    - require:
        - otherfile
    - require_in:
        - anotherfile
    - require_any:
        - yetanotherfile
        - onemorefile
