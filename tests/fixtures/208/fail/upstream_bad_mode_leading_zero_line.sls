
testfile:
  file.managed:
    - name: /tmp/badfile
    - user: root
    - group: root
    - mode: 600
    - file_mode: '660'
    - dir_mode: '775'
