{%- from tpldir ~ "/map.jinja" import nginx, pkg with context %}

nginx-package:
  pkg.installed:
    - name: {{ pkg }}

nginx-service:
  service.running:
    - name: {{ nginx.service }}
    - require:
      - pkg: nginx-package

nginx-container:
  docker_container.running:
    - image: nginx
