/etc/foo.conf:
  file.managed:
    - source: salt://foo.conf
    - template: jinja
    - context:
      custom-var: "override"
