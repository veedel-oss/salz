notify:
  event.fire_master:
    - data: {}
    - tag: deploy/done
venv:
  virtualenv.manage:
    - requirements: /srv/app/requirements.txt
restart:
  cmd.watch:
    - name: systemctl restart app
    - watch:
      - virtualenv: venv
