
example_file:
  file.managed:
    - name: /tmp/bad.txt
    - contents: |
        {{ salt['pillar.get']('item') }}
        {{ pillar.get('item') }}
        {{ pillar['item'] }}
        {{ pillar.get['item'] }} # this line is broken
        {{ salt['grains.get']('saltversion') }}
        {{ grains.get('saltversion') }}
        {{ grains['saltversion'] }}
        {{ grains.get['saltversion'] }} # this line is broken
