# Changelog

All notable changes to this project will be documented in this file.

This project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0](https://github.com/noirbizarre/mise-hooks/compare/0.1.0..0.2.0) - 2027-01-02

### 💫 Features

- Run the hook tasks of the projects of a Mise monorepo ([#45](https://github.com/noirbizarre/mise-hooks/issues/45)) - ([f762f25](https://github.com/noirbizarre/mise-hooks/commit/f762f25cec38670d022afc52d47fedf6e07bf72b))
- Include the changes of tasks in the commit with `hook:include-changes` ([#44](https://github.com/noirbizarre/mise-hooks/issues/44)) - ([679e2bf](https://github.com/noirbizarre/mise-hooks/commit/679e2bf549a5afc02a7578728414e3ecd0376e5e))
-  🚨 **breaking** Run tasks on more Git hooks, and on all of them with `hook:always` ([#43](https://github.com/noirbizarre/mise-hooks/issues/43)) - ([0931f21](https://github.com/noirbizarre/mise-hooks/commit/0931f21806a27cbc06ca2acc8fdee251515e5c14))
-  🚨 **breaking** Display the state and the result of each task ([#41](https://github.com/noirbizarre/mise-hooks/issues/41)) - ([7ec2726](https://github.com/noirbizarre/mise-hooks/commit/7ec27260b4813a55eac29faa13087e7364a153c8))
- Run the hook tasks by hand with `mh` and `mh --all` ([#40](https://github.com/noirbizarre/mise-hooks/issues/40)) - ([c015007](https://github.com/noirbizarre/mise-hooks/commit/c0150079b0ee941ad6f04594898862616af7705a))
- Pass the color choice to Mise and the tasks - ([88827bc](https://github.com/noirbizarre/mise-hooks/commit/88827bc89f1f9964c7e9baf80116ec13658ac8bc))
- Select the hook events to run with MH_HOOKS ([#34](https://github.com/noirbizarre/mise-hooks/issues/34)) - ([b2a8056](https://github.com/noirbizarre/mise-hooks/commit/b2a8056b54410263d0f93a8b5e233cdee118d9fb))
- Limit hook tasks to file types ([#33](https://github.com/noirbizarre/mise-hooks/issues/33)) - ([8bad374](https://github.com/noirbizarre/mise-hooks/commit/8bad374ec4f6d160c05421e371b625bb30388197))
- Check and correct whitespace, line endings and byte order marks ([#28](https://github.com/noirbizarre/mise-hooks/issues/28)) - ([5cd0ef0](https://github.com/noirbizarre/mise-hooks/commit/5cd0ef06fb3b6d70c2ee3f552da064e54a3750a4))
- Check conflicts, large files, submodules and branches ([#27](https://github.com/noirbizarre/mise-hooks/issues/27)) - ([f3d6d79](https://github.com/noirbizarre/mise-hooks/commit/f3d6d79e1bba5ad5c98d28c8be67a7e70c0dad1c))

### 📚 Documentation

- Only document the installation with Mise - ([97cbe8d](https://github.com/noirbizarre/mise-hooks/commit/97cbe8d0616c42172ec25610942185652c782934))
- Use tabs and reorder sections - ([128d969](https://github.com/noirbizarre/mise-hooks/commit/128d96981833f2ede6c4922c337f1885f552b933))
- Add a documentation site with recipes and a FAQ - ([9d587a8](https://github.com/noirbizarre/mise-hooks/commit/9d587a82b47fd1ef09975e14fe1ae720b435aafd))
- Describe when CI needs mh ([#29](https://github.com/noirbizarre/mise-hooks/issues/29)) - ([45d9e82](https://github.com/noirbizarre/mise-hooks/commit/45d9e82c3e02ea2532b51a5521bfa9c592a999cf))
- Record the architecture decisions ([#31](https://github.com/noirbizarre/mise-hooks/issues/31)) - ([3e03df1](https://github.com/noirbizarre/mise-hooks/commit/3e03df1fcb526cb831e389988533de53c94898f4))

### 🧪 Tests

- Check the list of the tasks on a terminal ([#42](https://github.com/noirbizarre/mise-hooks/issues/42)) - ([0c1a2ff](https://github.com/noirbizarre/mise-hooks/commit/0c1a2ff8cb81fd7e7374b2c6e1b7932b4c376041))
- Ignore the generated configuration in the recipes check - ([ed5d3d9](https://github.com/noirbizarre/mise-hooks/commit/ed5d3d9be8fe928fae30e51fcd79d62231a3cb41))
- Run the Python and Rust examples with their real tools - ([32f482c](https://github.com/noirbizarre/mise-hooks/commit/32f482c4bc7cb05ff85d6fcf0aad7e4b7b7c83af))

### 🏗️ Build

- Stop the Homebrew and AUR distribution in the template answers - ([9277ff9](https://github.com/noirbizarre/mise-hooks/commit/9277ff9cf4e80bac3bd2f2ea390802f19b07b8f4))

### 🧹 Chores

- Remove the unused preserve_order feature of serde_json - ([8e3b9b5](https://github.com/noirbizarre/mise-hooks/commit/8e3b9b5299fe0010e92b5e2ee64292c861d1c81b))

### Tpl

- Render rust at main - ([ac255e1](https://github.com/noirbizarre/mise-hooks/commit/ac255e10dd7357bb63faa3a319d67739a229dce4))
- Render rust at main - ([610f6bc](https://github.com/noirbizarre/mise-hooks/commit/610f6bc174fe3ced2247049afb8d032d8802584e))
- Render rust at main - ([84619e3](https://github.com/noirbizarre/mise-hooks/commit/84619e310ee2447f1d29caa0c0ae6bf54aaa36eb))

## 0.1.0 - 2026-12-30

### 💫 Features

- Run the tagged tasks on Git hooks ([#16](https://github.com/noirbizarre/mise-hooks/issues/16)) - ([5e9a70f](https://github.com/noirbizarre/mise-hooks/commit/5e9a70f63f8bdee3df355ec2124c5a64a3018118))
- Install and remove the Git hooks ([#13](https://github.com/noirbizarre/mise-hooks/issues/13)) - ([5315c63](https://github.com/noirbizarre/mise-hooks/commit/5315c6319b12ae2746b836c59f0a110b88ef26d1))
- List the tasks that run on hooks ([#11](https://github.com/noirbizarre/mise-hooks/issues/11)) - ([cbb52e8](https://github.com/noirbizarre/mise-hooks/commit/cbb52e826f62a5033b6dac02d7f2a3baa7ae5930))
- Name the executable mh - ([72a123d](https://github.com/noirbizarre/mise-hooks/commit/72a123d7f592b774477dd0ab8bc8eabd8ddae05c))
- Define the hook tag contract ([#8](https://github.com/noirbizarre/mise-hooks/issues/8)) - ([0912466](https://github.com/noirbizarre/mise-hooks/commit/091246626fd919a4f264693596001f1752a4da8b))

### 🐛 Bug Fixes

- Check again the files that a task modified ([#17](https://github.com/noirbizarre/mise-hooks/issues/17)) - ([36c836b](https://github.com/noirbizarre/mise-hooks/commit/36c836bc5113fba5ee332f0445efe1fa5ca55691))

### 📚 Documentation

- Document the workflow with a tested example and a demo ([#18](https://github.com/noirbizarre/mise-hooks/issues/18)) - ([b398b25](https://github.com/noirbizarre/mise-hooks/commit/b398b25298fe62691a4f70dfef1d1b5dd44aa510))

### 🔧 CI

- Check this repository with its own tagged tasks ([#19](https://github.com/noirbizarre/mise-hooks/issues/19)) - ([43eea70](https://github.com/noirbizarre/mise-hooks/commit/43eea7028eeb13358bc8f6328438ba567f33a13d))

### 🧹 Chores

- Bootstrap the project from rust.tpl - ([6ddcd8c](https://github.com/noirbizarre/mise-hooks/commit/6ddcd8cb66b7b5c1520e993b29404031b2389c79))

### Tpl

- Render rust at main - ([0a2225f](https://github.com/noirbizarre/mise-hooks/commit/0a2225fd5ae935e58179f7388c566f5524b6af2c))
- Render rust at main - ([1bf0224](https://github.com/noirbizarre/mise-hooks/commit/1bf0224035c6429d43d791fafc1184bcc63fc174))

## ❤️ New Contributors

* @noirbizarre made their first contribution in [#19](https://github.com/noirbizarre/mise-hooks/pull/19)
