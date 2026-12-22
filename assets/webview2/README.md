# WebView2Loader.dll (x64)

Chargeur WebView2 de Microsoft, redistribuable, repris tel quel de la crate
`webview2-com-sys` 0.39.1 (dossier `x64/`), qui le tient du SDK Microsoft
WebView2.

Avec la chaîne GNU, `wry` importe ce chargeur depuis une DLL. Hublot l'intègre
dans `hublot.exe` et ne le charge qu'au premier onglet web : `build.rs` génère
une bibliothèque d'import différé, et `web_embed.rs` écrit la DLL dans
`webview/` à côté de l'exe avant de la charger. L'exe reste unique, et il
démarre même si WebView2 est absent.
