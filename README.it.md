<div align="center">
  <img src="assets/icon.png" width="112" alt="">
  <h1>Copylatch</h1>
  <p><b>Ritrova e incolla quello che hai copiato sul Mac, anche giorni fa.</b><br>Gratuita e open source · macOS 14 o successivo · <a href="README.md">English</a></p>
  <p><a href="https://github.com/Antka5/Copylatch/releases/latest"><b>Scarica per Mac</b></a> · <a href="#installazione">Come aprirla la prima volta</a></p>
</div>

<p align="center">
  <a href="https://copylatch.antoniocogo.com/it/#film"><img src="docs/images/trailer-it.webp" width="800" alt="Copylatch ritrova il biglietto di un treno in uno screenshot, incolla un indirizzo riga per riga e copia un link da un codice QR."></a>
  <br><a href="https://copylatch.antoniocogo.com/it/#film">Guarda il video con l’audio</a>
</p>

Copi un link, poi un numero di telefono. E adesso ti serve di nuovo il link.

Premi **⇧⌘C** (Maiuscole + Comando + C) per aprire la cronologia degli appunti. Fai clic sul link, poi premi **⌘V** per incollarlo. Se non lo vedi subito, inizia a scrivere per cercarlo.

Copylatch salva la cronologia sul Mac e [carica in memoria solo quello che serve](docs/comparison.md#why-they-differ). Non serve un account e l’app non raccoglie statistiche.

## Prova così

- **Ritrova uno screenshot.** Hai copiato il biglietto di un treno? Cerca una parola che si legge nell’immagine, come «binario». Puoi cercare anche l’indirizzo web di un codice QR.
- **Compila un modulo.** Copia in una volta sola nome, via e città su tre righe. Seleziona il testo con le frecce in Copylatch e premi **⌥↩** (Opzione + Invio). Premi **⌘V** in ciascun campo per incollare la riga successiva.
- **Tieni pronta una risposta.** Premi **⌘N** per scriverla, dalle un nome e salvala con **⌘S**. La ritrovi in cima all’elenco.
- **Passi a un nuovo Mac?** Esporta la cronologia da **Impostazioni → Cronologia** e importala sull’altro Mac. Trasferisci i file originali a parte. Puoi anche importare la cronologia di Maccy.

[Tutte le funzioni](docs/features.it.md) · [Scorciatoie](docs/features.it.md#scorciatoie) · [Note di versione](CHANGELOG.md)

<details>
<summary>Novità e funzioni in sviluppo</summary>

- **Dalla 0.10** puoi raccogliere più elementi mentre li copi e poi incollarli in ordine. Puoi anche scegliere di incollare sempre senza formattazione.
- **Dalla 0.11** puoi unire testi con virgole o tabulazioni, filtrare per email, numero di telefono o colore e copiare un colore in esadecimale, RGB o HSL.

**In sviluppo** (funzioni assenti nella 0.11.0)

- [Aprire un’immagine, un file o un link con l’app che scegli](https://github.com/Antka5/Copylatch/pull/218).
- [Salvare una ricerca](https://github.com/Antka5/Copylatch/pull/216) e ordinare la cronologia per nome o per numero di copie.
- [Salvare il testo selezionato senza cambiare gli appunti](https://github.com/Antka5/Copylatch/pull/220) o inserire data e ora correnti in una risposta salvata.

[Leggi la roadmap](docs/roadmap.md)

</details>

## Installazione

1. Scarica il file `.dmg` dall’[ultima versione](https://github.com/Antka5/Copylatch/releases/latest). Aprilo e trascina Copylatch in Applicazioni. Funziona sui Mac con chip Apple o Intel.
2. Apri Copylatch. Apple non ha autenticato l’app, quindi macOS ti avviserà che non può verificarla. Chiudi l’avviso.
3. **Solo se ti fidi della provenienza del file**, vai in **Impostazioni di Sistema → Privacy e sicurezza → Apri comunque** e conferma. [Perché compare l’avviso](https://support.apple.com/it-it/102445).

<details>
<summary>Verificare il download, incollare in automatico o disinstallare l’app</summary>

Per verificare che GitHub abbia creato il file a partire da questo codice, usa la [CLI di GitHub](https://cli.github.com/manual/gh_attestation_verify) nella cartella dei download. Sostituisci il nome del file con quello che hai scaricato.

```bash
gh attestation verify Copylatch-0.11.0.dmg --repo Antka5/Copylatch
```

**Per incollare in automatico**, attiva **Incolla nell’app attiva** nelle impostazioni e premi **Consenti…**. Con questo permesso macOS autorizza il controllo di altre app. Copylatch lo usa per premere ⌘V. Per incollare a mano non serve alcun permesso.

**Usavi ClipStack?** Chiudi la vecchia app e rimuovila da Applicazioni. Copylatch conserva la cronologia e le impostazioni.

**Per disinstallare l’app**, vai in **Impostazioni → Informazioni → Disinstalla Copylatch…** e scegli se eliminare anche i dati. Se trascini l’app nel Cestino, i dati restano sul Mac.

</details>

## Privacy

**La cronologia e i file esportati non sono cifrati.** Chi ha accesso a questi dati può leggerli. Alcune password possono finire nella cronologia, soprattutto se le copi da un’estensione del browser. Prima di copiare qualcosa di riservato, metti in pausa Copylatch per la prossima copia.

Puoi escludere singole app dalla cronologia. Puoi anche eliminare quello che hai copiato o usato negli ultimi 5, 15 o 60 minuti, oppure svuotare la cronologia all’uscita. Gli elementi fissati restano.

<details>
<summary>Che cosa resta fuori dalla cronologia? Quando si collega a internet?</summary>

- Copylatch ignora i contenuti che un’app segnala come riservati. In Chrome e nei browser simili esclude le copie che il browser attribuisce alla finestra dell’estensione di 1Password, Bitwarden, LastPass, Dashlane, Proton Pass, NordPass, KeePassXC o Enpass. Le password copiate dalle estensioni di Safari o Firefox o da un’estensione dentro una pagina web possono essere salvate come testo normale.
- Copylatch ignora le copie che Firefox segnala come private e quelle dalle finestre private di Safari e Chrome quando macOS le riconosce. In Safari il pulsante Copia di una pagina può comunque salvare il testo nella cronologia.
- Di norma, chiavi, token e numeri di carta riconosciuti appaiono come puntini e restano in memoria per dieci minuti dall’ultimo uso. Se li conservi o li fissi, vengono salvati sul disco.
- La cronologia si trova in `~/Library/Application Support/Copylatch`. Il Mac legge il testo nelle immagini. Una volta al giorno Copylatch cerca aggiornamenti su GitHub senza inviare i tuoi appunti. Puoi disattivare il controllo.

[Altre impostazioni di privacy](docs/features.it.md#privacy) · [Segnala un problema di sicurezza in privato](SECURITY.md)

</details>

## Contribuire

[Come compilare l’app](README.md#build) · [Come contribuire](CONTRIBUTING.md) · [Aiuta con le traduzioni](https://github.com/Antka5/Copylatch/issues/new?template=language.yml) · [Com’è fatta](docs/design.md) · [Licenza MIT](LICENSE)
