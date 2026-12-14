/etc/motd:
  file.managed:
    - contents: hello

vim:
  pkg:
    - installed

nginx:
  service.running: []
