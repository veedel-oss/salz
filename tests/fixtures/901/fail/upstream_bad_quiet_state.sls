
getpip:
  cmd.run:
    - name: /usr/bin/python /usr/local/sbin/get-pip.py
    - unless: which pip
    - require:
      - pkg: python
      - file: /usr/local/sbin/get-pip.py
    - quiet  # This is the ninth line

getpip2:
  cmd.run:
    - name: /usr/bin/python /usr/local/sbin/get-pip.py
    - quiet

getpip3:
  cmd.run:
    - name: /usr/bin/python /usr/local/sbin/get-pip.py
    - quiet # noqa: 901

# Allow quiet option to be encapsulated by Jinja statements
get_pip_jinja:
  cmd.run:
    - name: /usr/bin/python /usr/local/sbin/get-pip.py
{% if pillar.get('quiet') %}
    - quiet
{% endif %}
