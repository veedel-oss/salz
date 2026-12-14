/etc/foo.conf:
  file.managed:
    - source: salt://foo.conf
    - template: jinja
    - context:
      nested:
        key: value
