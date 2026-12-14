/tmp/a:
  file.managed:
    - contents: {{ salt.pillar.get['item'] }}
