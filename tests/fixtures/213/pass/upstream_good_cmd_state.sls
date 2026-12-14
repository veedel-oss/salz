
run_postinstall:
  cmd.run:
    - name: echo hello
    - cwd: /
    - onchanges:
        - pkg: mycustompkg
