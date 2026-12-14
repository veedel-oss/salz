# Third-party notices

salz is an independent reimplementation of salt-lint in Rust. Parts of salz
are derived from salt-lint:

- rule IDs, rule descriptions and messages, and detection patterns
  (documented in `docs/rules.md`);
- test fixtures under `tests/fixtures/` copied from salt-lint's unit tests
  (`tests/unit/*.py`). Each such file is listed in the `origin` field of the
  `expected.json` next to it.

- Project: salt-lint — https://github.com/warpnet/salt-lint
- Version used: `main` at commit `172f9121d82ff8452f7852877ccf34b33b50db8e` (2026-05-06)
- License: MIT (verified from the repository's `LICENSE` and `LICENSE.ansible-lint`)

The salt-lint unit tests carry these copyright notices:

```
Copyright (c) 2013-2018 Will Thames <will@thames.id.au>
Copyright (c) 2018 Ansible by Red Hat
Copyright (c) 2020 Warpnet B.V.
Modified work Copyright (c) 2020-2021 Warpnet B.V.
Copyright (c) 2021 Yury Bushmelev
Copyright (c) 2026 Warpnet B.V.
```

## salt-lint license (`LICENSE`)

```
MIT License

Copyright (c) 2020,2023 Warpnet B.V.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## ansible-lint license (`LICENSE.ansible-lint` in salt-lint)

```
salt-lint is licensed under the MIT license; see the file LICENSE for details.

salt-lint includes code from ansible-lint, which is licensed under the MIT
license. The copyright and license is included below for compliance with
ansible-lint's terms.

----------------------------------------------------------------------

Copyright (c) 2013-2018 Will Thames <will@thames.id.au>
Copyright (c) 2018 Ansible by Red Hat


Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```
