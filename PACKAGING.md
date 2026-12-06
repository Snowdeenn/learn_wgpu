# Distribution de la scène

Les dossiers `dist/windows-x86_64` et `dist/linux-x86_64` contiennent chacun
le programme natif et ses assets. Copier le dossier complet sur la machine cible.
Rust et Cargo ne sont nécessaires que pour reconstruire les packages.

- Windows : lancer `learn_wgpu.exe` directement.
- Linux : lancer `learn_wgpu` depuis un bureau graphique ou un terminal.
  L'archive `dist/linux-x86_64.tar.gz` préserve le droit d'exécution lors du transfert.

Un GPU et ses pilotes compatibles WGPU sont nécessaires. La version Linux utilise
les bibliothèques système du bureau (X11/Wayland, xkbcommon et glibc) ; elle doit
être utilisée sur une distribution compatible avec celle de compilation.
Le package Linux fourni est compilé avec Debian ; ses symboles liés demandent
glibc 2.39 ou plus récent. Windows peut
nécessiter le runtime Microsoft Visual C++ 2015–2022 (x64) s'il est absent.

La scène Windows a été lancée depuis un autre répertoire pour vérifier les
assets. La compilation Linux et la résolution de ses bibliothèques liées ont
été vérifiées ; le rendu Linux reste à essayer sur un bureau graphique, car
la session WSL de compilation n'a pas d'affichage X11/Wayland accessible.

## Reconstruire

Depuis PowerShell sous Windows : `./scripts/package.ps1`.

Sous Linux : `bash scripts/package.sh`.

Depuis Windows avec Debian WSL installé :
`wsl -d Debian -- bash -lc 'cd /mnt/d/projects/learn_wgpu && bash scripts/package.sh'`.

Les assets placés à côté du programme sont utilisés indépendamment du répertoire
depuis lequel il est lancé. Les shaders sont intégrés à la compilation.
