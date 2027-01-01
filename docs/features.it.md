# Che cosa fa Copylatch

[English](features.md) · [Scorciatoie](#scorciatoie) · [Privacy](../README.it.md#privacy)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/panel-dark.png">
  <img src="images/panel-light.png" width="746" alt="Il pannello di Copylatch con l'anteprima di un'immagine copiata">
</picture>

## Trovare

- **Cerca** ignorando maiuscole e accenti: le parole trovate sono evidenziate.
- **Testo nelle immagini.** La ricerca trova una schermata dal testo che contiene, e quel testo si può copiare. Lo legge macOS sul tuo Mac, in un processo a parte, chiuso alla rete e alla cronologia dovunque macOS riesca ad avviarne la sandbox, e si può disattivare.
- **Codici QR nelle immagini.** Puoi cercare un indirizzo web contenuto in un codice QR o scegliere **Copia link** nell’anteprima o nel menu. L’anteprima mostra il primo indirizzo e quanti altri ce ne sono. Copylatch copia fino a 20 link diversi, uno per riga, senza aprirli. Scarta gli indirizzi con credenziali di accesso. Un link come `https://example.org/?password=orchid7` viene salvato in chiaro, come se lo avessi copiato. Se attivi **Nascondi chiavi e numeri di carta** più tardi, i link già salvati restano come sono. Se disattivi **Riconosci il testo per cercarlo e copiarlo**, si ferma anche la lettura dei codici QR. Le immagini già lette restano come sono.
- **Filtra** per testo, immagini, link e file, oppure con `app:safari` e `tipo:immagini` nella ricerca.
- **Indirizzi email, colori e numeri di telefono.** Scegli un tipo dal pulsante dei filtri in fondo alla ricerca oppure scrivi `tipo:email`, `tipo:colore` o `tipo:telefono`. Prova `tipo:email app:safari`. Trovi un indirizzo singolo (anche con `mailto:`), un colore come `#FF8800` o un probabile numero di telefono con il + iniziale o le cifre a gruppi. Un numero come `3331234567` potrebbe essere un ordine, quindi cercalo direttamente. Scegliendo un tipo dal menu torni al filtro Tutto e conservi le parole e la data.
- **Cerca per giorno:** lo stesso menu offre oggi, ieri, gli ultimi 7 e gli ultimi 30 giorni. Puoi anche scrivere una data, come `data:24/12`, e aggiungere altre parole.
- **Testi tuoi:** con ⌘N ne scrivi uno nuovo, come una risposta che mandi spesso. Se vuoi gli dai un nome, e resta tra gli elementi fissati, pronto da incollare.
- **Torna al suo posto.** Hai trovato ciò che cercavi? ⌘L svuota la ricerca e mostra quell'elemento nella lista completa, fra quelli prima e dopo. La lista segue l'ultimo uso, quindi un elemento che hai incollato di nuovo sta accanto a ciò che hai usato in quel momento. Quelli fissati si vedono tra i fissati.
- **Dà un nome alle cose.** Con ⌘R un elemento diventa «IBAN» o «Indirizzo ufficio», e la lista lo mostra al posto delle prime parole. La ricerca trova sia il nome sia il contenuto, e ciò che incolli non cambia.
- **Dice da dove viene una copia:** app, data, numero di copie e, quando il browser lo comunica, il sito.
- **Colori.** Copia un codice come `#FF8800`, `rgb(255, 136, 0)` o `hsl(32, 100%, 50%)` per vedere il colore nell’elenco e più grande nell’anteprima. Fai clic con il tasto destro e scegli **Copia colore come** per cambiare formato. L’opacità resta la stessa e nella cronologia rimane solo l’originale.

## Usare

- **Più elementi insieme.** Sceglili con ⌘-clic, ⇧-clic o ⇧↑ ⇧↓, poi fai clic su uno di loro per incollarli in una volta, nell'ordine in cui li hai scelti. Testi e link vanno uno sotto l'altro, immagini e file come se li avessi copiati insieme nel Finder. I due tipi non si mescolano.
- **Unisci i testi con un separatore.** Seleziona più testi o link e apri il loro menu per unirli con uno spazio, una virgola, una tabulazione o una riga vuota. **Salva come unico elemento fissato** li mette uno sotto l’altro e conserva il risultato per riusarlo.
- **Oppure uno alla volta.** Sceglili e premi ⌥↩: ogni ⌘V incolla il successivo, così compili un modulo senza tornare al pannello. Qui testi, immagini e file si possono mescolare. Un numero accanto all'icona nella barra dei menu dice quanti ne mancano.
- **Incolla una riga alla volta.** Seleziona un testo con 2–999 righe non vuote e fino a 1 MB di testo semplice, poi premi ⌥↩ o scegli **Incolla una riga alla volta**. Se **Incolla nell’app attiva** è attivo e ha il permesso, la prima riga viene incollata subito. Con ⌘⌥↩ aspetta il primo ⌘V. Ogni ⌘V incolla la riga successiva come testo semplice. Se appare `!` accanto al numero, scegli **Passa al successivo** o **Smetti di incollare uno alla volta** dal menu dell’icona o dell’ingranaggio.
- **Raccogli, poi incolla in ordine.** Scegli **Raccogli e incolla in ordine** dal menu, copia quello che ti serve in qualsiasi app, poi scegli **Incolla in ordine**. Ogni ⌘V incolla il successivo. Mentre raccogli, un numero con il più conta le copie e ⌘V incolla sempre l'ultima. Nelle impostazioni puoi darle una scorciatoia.
- **Usa un elemento una volta sola.** Fai clic destro su un elemento non fissato e scegli **Incolla ed elimina** o **Copia ed elimina**. Esce dalla cronologia senza possibilità di annullare e puoi incollarlo fino alla prossima copia. Se copi altro prima di incollarlo, l’elemento è perso. Per i file si elimina solo la voce nella cronologia.
- **Correggi prima di incollare:** ⌘E apre un testo o un link in una piccola finestra. Lo modifichi, poi lo incolli o lo salvi al posto di quello vecchio.
- **Immagini** che si ingrandiscono quando ci passi sopra, da trascinare in altre app o salvare come file.
- **Condivisione** con AirDrop, Messaggi, Mail e le altre app del menu di condivisione del Mac: fai clic destro su un elemento e scegli **Condividi…**
- **Apri con.** Fai clic destro su un’immagine, un file o un link per scegliere un’app. Con VoiceOver, premi ⌃↩ per aprire il menu dell’elemento e raggiungere il sottomenu. Copylatch dà all’app una copia dell’immagine. Per conservare le modifiche, salvale da un’altra parte. I file si aprono dove si trovano, come nel Finder.
- **Nessun permesso.** Scegli un elemento e viene copiato, con o senza formattazione, pronto da incollare. Se lo attivi, può anche incollare da sola.
- **Non trovi l’icona?** Apri di nuovo Copylatch dal Finder o da Spotlight, e si apre il pannello.

<img src="images/demo.gif" width="800" alt="Scrivendo «platform» Copylatch trova l'immagine di un biglietto del treno, che viene incollata in una nota. Poi tre elementi vengono scelti insieme e incollati uno alla volta in un modulo">

## Conservare

- **Aggiungi senza copiare.** Seleziona un testo in un’altra app e scegli **Servizi → Aggiungi a Copylatch**. Salva il testo senza formattazione e lascia intatti gli appunti. Se il testo è già nella cronologia, conserva la formattazione e i dettagli esistenti. Funziona anche durante una pausa. Copylatch rifiuta la richiesta se l’app in primo piano è esclusa, anche tramite **Non salvare più da**. Rifiuta anche le selezioni che macOS segnala come private.
- **Vieni da Maccy?** Porta con te la sua cronologia, dal pannello vuoto o da **Impostazioni → Cronologia**: date, elementi fissati, i loro nomi e immagini. Quello che Copylatch non salverebbe resta fuori, e Maccy conserva tutto.
- **Una copia di sicurezza o un nuovo Mac.** In **Impostazioni → Cronologia** puoi esportare un file `.copylatch` e importarlo di nuovo. Conserva i testi con la formattazione, le immagini, le date, i nomi e l’ordine degli elementi fissati. Dei file copiati conserva la posizione e gli eventuali testi o immagini copiati insieme. Trasferisci i file a parte. Puoi portare con te anche le impostazioni, da **Generali**.
  - **Chiunque abbia il file può leggerlo.** Restano fuori gli elementi eliminati, le chiavi e i numeri di carta nascosti. Una chiave che hai scelto di conservare può esserci.
  - L’importazione aggiunge elementi alla cronologia. Quelli che hai già possono ricevere un nome se manca o venire fissati. Questo Mac decide cosa salvare, quali app ignorare e quali chiavi nascondere. Gli elementi fissati possono contenere chiavi e non hanno limiti di tempo o spazio. Copylatch ti dice quanti elementi ha lasciato fuori.
- **Elementi fissati** sempre in cima, nell'ordine che preferisci: trascinali più su o più giù. Con un clic sul loro titolo si nascondono.
- **Limiti di tempo e spazio.** Scegli per quanti giorni tenere testo, immagini e file, ognuno per conto suo, e uno spazio massimo unico per tutti. Gli elementi fissati non scadono.
- **Cancella quando esci.** Attivalo in **Impostazioni → Cronologia**: quando esci, fai il logout o spegni il Mac restano solo gli elementi fissati. Un blocco o un aggiornamento di Copylatch non cancellano niente. Se in quel momento il disco non è scrivibile, riprova alla prossima uscita. All’inizio è disattivato.
- **Eliminato per sbaglio?** ⌫ elimina gli elementi selezionati senza chiedere, e ⌘Z li riporta indietro, un'eliminazione dopo l'altra, finché il pannello è aperto. Annulla anche quando fissi un elemento e lo perdi di vista.
- **Pausa** solo per la prossima copia, per 15 minuti, per un'ora, fino a domani mattina o finché non riprendi tu. Tranne nell'ultimo caso, ricomincia a salvare da sola.

## Privacy

- **Chiavi nei link.** Se nascondi le chiavi e un link nel testo formattato ne contiene una, Copylatch salva solo il testo semplice. Controlla HTML e RTF fino a 1 MB ciascuno.
- **Finestre private.** Copylatch lascia fuori le copie che Firefox segnala come private. In Safari e Chrome lascia fuori le copie dalle finestre private quando macOS le segnala. Il pulsante Copia di una pagina in Safari può salvare il testo nella cronologia.
- **Escludere un'app.** Fai clic destro su un elemento e scegli **Non salvare più da** con il nome della sua app. L'elenco è nelle impostazioni. Puoi anche eliminare gli elementi non fissati copiati da quell’app. Conta l’ultima copia. ⌘Z annulla entrambe le azioni finché il pannello è aperto. Se aggiungi l’app nelle impostazioni, gli elementi nascosti spariscono subito e Copylatch ti chiede se eliminare gli altri non fissati.
- **Elimina gli ultimi**, nel menu dell’icona, elimina gli elementi non fissati copiati o usati negli ultimi 5, 15 o 60 minuti. Controlla il numero prima di confermare. Non puoi annullare l’operazione. Le copie ancora in arrivo quando compare la domanda sono escluse dal conteggio e possono comparire più tardi. Gli appunti del Mac non vengono svuotati.

## A modo tuo

- **Senza formattazione, se vuoi.** Attiva **Togli la formattazione dai testi** in Generali: i testi che scegli arrivano senza caratteri e colori. Tieni premuto ⇧ per conservarli. Link, immagini e file restano come sono. All’inizio è disattivata.
- **Oggetti di Figma.** Una forma senza testo compare come **Figma**. Quando la scegli, conserva i dati dell’oggetto anche se hai attivato **Togli la formattazione dai testi**.
- **Come piace a te:** chiara, scura o come il Mac, con il colore, le righe per elemento e la dimensione del testo che preferisci. Mentre scegli, le impostazioni mostrano un esempio.
- **Un pannello su misura.** Trascinalo da un punto vuoto per spostarlo o da un bordo per ridimensionarlo: da lì in poi si apre così. Un pulsante lo riporta al suo posto e alle dimensioni di sempre.
- **Non disturba:** l'icona lampeggia a ogni copia, anche quando ne riprendi una vecchia. Se qualcosa non si può salvare diventa un avviso, e il suo menu dice che cosa. Suono e notifiche ci sono, ma partono spenti. Se ti piacciono i suoni, ne scegli uno da un menu di nove, tutti brevi. Quando incolli più elementi uno alla volta, un altro suono ti dice che sei arrivato all'ultimo.
- **Dieci lingue:** italiano, inglese, tedesco, spagnolo, francese, portoghese brasiliano, olandese, polacco, giapponese e cinese semplificato. Copylatch segue quella del Mac, oppure la scegli nelle impostazioni. Puoi [aiutare con una traduzione](https://github.com/Antka5/Copylatch/issues/new?template=language.yml), o proporre un’altra lingua.
- **VoiceOver.** Le frecce leggono ogni elemento, una ricerca dice quanti ce ne sono e ogni riga offre quello che ci puoi fare.
- **Impostazioni da portare con te.** Le esporti in un file e le importi di nuovo, su questo Mac o su un altro.
- **Aggiornamenti.** Una volta al giorno cerca una nuova versione e te la propone: la installi, la salti o decidi più tardi. Puoi anche cercarla a mano o disattivare la ricerca automatica.

## Scorciatoie

| Tasti | Che cosa fanno |
| --- | --- |
| ⇧⌘C | Apre o chiude Copylatch. Si cambia nelle impostazioni |
| ⇧⌘C, C, C… | Come ⌘Tab: tieni premuti ⇧⌘, premi ancora C per tornare indietro di una copia alla volta e rilascia per scegliere. ⎋ chiude senza scegliere |
| ↑ ↓ | Spostarsi |
| ↩ | Copia, o incolla se lo hai attivato. Se non c'è nulla di selezionato, usa il primo elemento |
| ⇧↩ | Lo stesso, come testo semplice |
| ⌘-clic | Sceglie un elemento in più, o lo toglie |
| ⇧-clic | Se ne hai già scelti, aggiunge tutti quelli fino a lì. Altrimenti fa come ⇧↩ |
| ⇧↑ ⇧↓ | Sceglie un elemento in più sopra o sotto, o torna indietro |
| ⌥↩ | Incolla uno alla volta gli elementi scelti o le righe di un testo. Con più elementi, usa ⇧ per passare tra testo semplice e formattato |
| ⌘C | Copia senza incollare |
| ⌘1 … ⌘9 | Sceglie uno dei primi nove elementi |
| ⇥ | Filtro successivo |
| ⌘E | Modifica un testo o un link. Nella sua finestra ⌘↩ lo incolla e ⌘S lo salva |
| ⌘N | Scrive un nuovo testo. Nella sua finestra ⌘↩ o ⌘S lo salva e lo fissa |
| ⌘P | Fissa o non fissa più, anche più elementi |
| ⌘R | Rinomina. ↩ conserva il nome, ⎋ no, e un nome vuoto fa tornare il titolo |
| ⌘L | Con una ricerca o un filtro, mostra l'elemento selezionato al suo posto nella lista completa |
| ⌥⌘↑ ⌥⌘↓ | Sposta su o giù un elemento fissato |
| ← | Su un elemento fissato, nasconde quelli fissati sotto il loro titolo. Lì → o ↩ li mostra di nuovo |
| ⌘S | Salva l'immagine |
| ⌘O | Apre il link o la pagina di provenienza |
| ⌫ o ⌘⌫ | Elimina gli elementi selezionati. Se nella ricerca c'è del testo, ⌫ cancella sempre quello, e così fa ⌘⌫ mentre scrivi |
| ⌘Z | Annulla l'ultima eliminazione, anche più volte, finché il pannello è aperto |
| ⌃↩ | Apre il menu dell'elemento, come il clic destro |
| ⌘, | Impostazioni |

In fondo al pannello ci sono i più utili in ogni momento, e il menu che si apre con il clic destro su un elemento mostra i tasti delle sue azioni.

L'ingranaggio nel pannello apre un menu per scrivere un nuovo testo, raccogliere copie, cercare aggiornamenti, cambiare le impostazioni, uscire da Copylatch o smettere di incollare uno alla volta. Con un clic destro sull'icona nella barra dei menu fai le stesse cose, metti in pausa Copylatch o cancelli la cronologia.
