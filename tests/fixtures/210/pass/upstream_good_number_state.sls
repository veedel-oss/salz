
testdirectory:
  file.recurse:
    - name: /tmp/directory
    - file_mode: 700
    - dir_mode: '0775'

testdirectory02:
  file.recurse:
    - name: /tmp/directory02
    - file_mode: 0
    - dir_mode: "0775"

# Non-number values should be skipped, for more information see:
# https://github.com/warpnet/salt-lint/issues/68
apache_disable_default_site:
  apache_site.disabled:
    - name: 000-default

# MAC addresses shouldn't be matched, for more information see:
# https://github.com/warpnet/salt-lint/issues/202
infoblox_remove_record1:
  infoblox_host_record.absent:
    - mac: 4c:f2:d3:1b:2e:05

infoblox_remove_record2:
  infoblox_host_record.absent:
    - mac: 05:f2:d3:1b:2e:4c

# time values should not trigger this rule
some_calendar_entry:
  file.managed:
    - name: /tmp/my_unit_file
    - contents: |
        oncalendar=Sun 18:00
