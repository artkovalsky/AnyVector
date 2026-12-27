# Respostas para as issues (postadas)

São 32 respostas para as versões Windows 0.8.0 e Linux 0.2.0. Em cada uma, a primeira linha é um resumo para você; o texto citado é o que vai para o GitHub.

## Responder e fechar (25)

### [128](https://github.com/toim22/AnyVector/issues/128) Implement proven enhancements created with macros

Comandos inspirados nas macros.

> Thanks for the list! These are now part of AnyVector:
>
> - **Toggle View** (Shift+F9) switches between the last two view modes.
> - **Quick Dimensions** (Object menu) adds the width and height of the selection.
> - **Divide Rectangle** (Object menu) splits a rectangle into columns and rows.
> - **Distribute** has eight commands, for edges, centers and spacing.
> - The **area and outline length** of the selection show in the status bar and in the Properties docker.
>
> If you miss another macro, please send it as a new idea and say what it does.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [167](https://github.com/toim22/AnyVector/issues/167) Blend issues

Mistura entre ovais agora gera ovais, não octógonos.

> Thanks for the report! The steps of a blend are now made of real curves, so a blend between two ovals gives ovals at any zoom, on screen and in exports.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows); Help ▸ Updates in the app will offer it.

### [173](https://github.com/toim22/AnyVector/issues/173) Add Esperanto (eo) language support – Translation available and tested

Esperanto incluído, com agradecimento.

> Dankon! Esperanto is now one of AnyVector's languages, based on the translation you sent. You can choose it in Options; Windows has no Esperanto display language, so AnyVector can't select it by itself.
>
> We corrected a number of lines and translated the texts that are new in this version. No fluent speaker has read the result yet, so corrections from Esperanta Ambasadejo are very welcome here or in a new issue.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [175](https://github.com/toim22/AnyVector/issues/175) Ttemplate file location

A pasta de modelos escolhida agora é usada e guardada.

> Thanks for the report and the video! The Templates folder you set in File Locations is now kept, and File ▸ New from Template lists the templates of that folder. If the settings can't be written to disk, AnyVector now says so and names the file.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [176](https://github.com/toim22/AnyVector/issues/176) Guide lines options

Guias têm barra de propriedades, docker e página de opções.

> Thanks for the report! A selected guideline now has its own property bar with position, angle and center of rotation. The Guidelines docker shows the same selection, and Options ▸ Document ▸ Guidelines lets you add lines at a typed angle and use presets.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [177](https://github.com/toim22/AnyVector/issues/177) Operations with Objects

Frente menos trás e trás menos frente deixam um objeto só.

> Thanks for the videos! Front Minus Back and Back Minus Front were revised. Both now always leave one object, which stays selected, from the property bar, the Object menu and the Shaping docker alike. When nothing can be cut, for example because the objects don't overlap, AnyVector says why.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [178](https://github.com/toim22/AnyVector/issues/178) Interactive fill

Preenchimento interativo com várias cores e ângulo.

> Thanks for the report! With the Interactive Fill tool you can now add, move, recolor and remove colors directly on the gradient line, and drag the midpoint between two colors. The angle can be typed on the property bar, or held to steps with Ctrl while you drag.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [179](https://github.com/toim22/AnyVector/issues/179) Dimension tool

Cotas acompanham o objeto, têm fonte e tamanho, e linha preta.

> Thanks for the report! Dimensions now follow the objects they measure: snap the ends to an object, then move, resize or turn it, and the value follows. The font and the font size are on the property bar, for selected dimensions and for the next ones you draw. New dimensions are drawn in black.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [180](https://github.com/toim22/AnyVector/issues/180) Drawing Scale

Escala de desenho na barra e nas réguas.

> Thanks for the detailed report! The drawing scale is now on the property bar when nothing is selected, and in Options ▸ Rulers. Pick one of the preset scales or type your own. The rulers, positions, sizes, distances and dimensions then read at real-world size, while the page and exports keep their paper size.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [181](https://github.com/toim22/AnyVector/issues/181) Black color sample out of position

Preto é a primeira cor da escala de cinza.

> Thanks for the report! Black is now the first swatch after No Color, followed by the grays from dark to light. It also looks black on screen, instead of dark gray.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [182](https://github.com/toim22/AnyVector/issues/182) App on screen

Botão » mostra os itens que não cabem na barra.

> Thanks for the report! When a bar doesn't fit the window, a » button now appears at its end. Click it to reach the items that don't fit; they work there as they do on the bar.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [183](https://github.com/toim22/AnyVector/issues/183) Contour tool in object and words

Contorno lembra os últimos valores e se separa da palavra inteira.

> Thanks for the videos! The Contour tool now starts with the values you used last, colors and steps included. A contour on a word can be separated from it: Break Contour Apart (Ctrl+K) puts the contour in a group behind the word, and the word stays one editable text. The command is in the Object menu and in the right-click menu.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [184](https://github.com/toim22/AnyVector/issues/184) Extrude options

Extrusão com alças, separação do objeto e imagens dos tipos.

> Thanks for the videos! The Extrude tool now has handles on the drawing: drag the x to move the vanishing point and the slider to change the depth. Click the object again for the circle that rotates the extrusion. Break Extrude Group Apart separates the extrusion from the object, with Use object fill its colors follow the object's fill, and the list of types shows a picture of each one.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [185](https://github.com/toim22/AnyVector/issues/185) Blend tool object order

Ordem funciona com misturas.

> Thanks for the report! The commands in Object ▸ Order now work on blends and on the objects they are made of, from the menu and from the keyboard. A command is gray only when it would change nothing.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [186](https://github.com/toim22/AnyVector/issues/186) Transparency in Lens Options

A cor da lente acompanha a cor do objeto.

> Thanks for the report! A lens now takes its color from its object, as in CorelDRAW. Change the object's fill and the lens follows, and a color chosen for the lens becomes the object's fill. Each object keeps its own lens color, so the last one used no longer carries over.
>
> Lenses in drawings saved by older versions keep the color they had.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [187](https://github.com/toim22/AnyVector/issues/187) Work with texts

Os quatro pontos sobre textos.

> Thanks for the clear list and the videos! All four points are in this version:
>
> 1. The font list shows each name in its own letters.
> 2. Letters can be changed one by one. With the Shape tool, click the node of a letter to move it, or set its size, position and angle on the property bar. The Text docker has the spacing of the selected letters.
> 3. Type any part of a font's name in the font box to find it.
> 4. Convert Outline to Object (Ctrl+Shift+Q) turns the outline of a word into one separate object, and the word stays one editable text.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [188](https://github.com/toim22/AnyVector/issues/188) Filling Powerclip

Colorir um PowerClip não muda o conteúdo.

> Thanks for the report! Coloring a PowerClip now changes only its frame. The objects inside keep their own colors, and the same goes for outlines, transparency and effects.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [189](https://github.com/toim22/AnyVector/issues/189) Perpective in objects

Perspectiva com grade e cantos para arrastar.

> Thanks for the report! Object ▸ Perspective ▸ Add Perspective now shows a red dashed grid over the object, with a node at each corner. Drag the corners or the vanishing points to set the view. Text in perspective stays editable.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [190](https://github.com/toim22/AnyVector/issues/190) Angle guidelines are rigid.

Guias inclinadas podem ser movidas, giradas e apagadas.

> Thanks for the report! Any guideline can now be selected, moved and turned, angled ones included. Click a guideline to select it, click again for its rotation handles, or type the angle on the property bar. The right-click menu of a guideline has Delete and Lock.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [191](https://github.com/toim22/AnyVector/issues/191) [Bug] Installed Chinese fonts (CJK) not recognized on Windows 10. Only Latin fonts work

Fontes chinesas instaladas são reconhecidas.

> Thanks for the detailed report! Installed Chinese, Japanese and Korean fonts are now found by all their names, so 思源宋体 CN and Source Han Serif CN lead to the same font. Fonts that Windows lists from other folders are read too. The message about a missing font also no longer translates font names: "冲击效果" was the font Impact.
>
> If your file still shows the message, please reply here with the font name it gives.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [192](https://github.com/toim22/AnyVector/issues/192) Export not working

A janela de exportar não abre mais em branco.

> Thanks for the report! The settings and the OK button were pushed out of the export window, so it looked blank. They are now always in view, and OK writes the PNG.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [194](https://github.com/toim22/AnyVector/issues/194) Feature Request: Live Font Preview on Hover

Prévia da fonte no desenho ao passar o mouse.

> Thanks for the well-described request! Point at a font in the list, with the mouse or the arrow keys, and the selected text shows in it right away. A click or Enter applies the font; Esc leaves the text as it was. The list also shows each font name in its own letters.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [195](https://github.com/toim22/AnyVector/issues/195) Gutscheinkarten

Modelos de vale-presente (resposta em alemão).

> Danke für die Idee! Unter File ▸ New from Template gibt es jetzt drei Vorlagen: eine Gutscheinkarte und eine leere Faltkarte, beide als A4-Blatt, das auf A5 gefaltet wird, sowie vier A6-Gutscheine auf einem A4-Blatt mit Schnittmarken.
>
> Ab sofort in [AnyVector 0.2.0 für Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux) verfügbar; Help ▸ Updates im Programm bietet das Update an.

### [196](https://github.com/toim22/AnyVector/issues/196) exportar em PNG não fiunciona, apenas abre uma tela em branco

A janela de exportar não abre mais em branco (resposta em português).

> Obrigado pelo aviso! As opções e o botão OK ficavam para fora da janela de exportação, e por isso ela parecia vazia. Agora eles aparecem sempre, e o PNG é gravado normalmente.
>
> Já está disponível no [AnyVector 0.8.0 para Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows); Help ▸ Updates, no próprio programa, oferece a atualização.

### [198](https://github.com/toim22/AnyVector/issues/198) Fonts

Mesmo pedido da 194.

> Thanks for the idea! The font list now shows each font name in its own letters. Point at a font, without clicking, and the selected text on the drawing shows in it.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows); Help ▸ Updates in the app will offer it.

## Responder e deixar aberta, até alguém confirmar (7)

### [166](https://github.com/toim22/AnyVector/issues/166) Issues when opening some Adobe Illustrator files

Não reproduzido com o arquivo da pessoa.

> Thanks for the report! AnyVector now understands `annotatepage`. It draws nothing, so nothing was missing from your drawing because of it, and the message no longer appears for it.
>
> We didn't have perfecta2.ai itself to test with. If it still looks different from the original, please send another report with the file attached.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows); Help ▸ Updates in the app will offer it.

### [168](https://github.com/toim22/AnyVector/issues/168) Optimize the AnyVector software to run smoothly on older hardware

Placas antigas; não testado nesse tipo de máquina.

> Thanks for the idea! When the graphics card can't be used, AnyVector now tries OpenGL and then draws without the card. You can also turn off "Use hardware acceleration" in Options ▸ Global ▸ General. Files open in the background, and zooming and panning are lighter with large drawings.
>
> We haven't tried it on a 2nd-generation Core i3, so we'd like to hear how it runs there.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows); Help ▸ Updates in the app will offer it.

### [169](https://github.com/toim22/AnyVector/issues/169) I hope AnyCut can add a feature to send files directly to a cutting plotter vinyl cutter

Send to Cutter; não testado em máquina real.

> Thanks for the idea and the video! File ▸ Send to Cutter now sends the drawing straight to a vinyl cutter or plotter, through a printer queue, a serial port or the network, or saves a file for the machine's own software. You can set speed, force, blade offset, overcut and copies, and cut the page, the selection or only the contour lines.
>
> It is not a full spooler like VinylMaster's, and we haven't tried it on a real machine yet. Please start with a small test cut and tell us the model and how it went.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows); Help ▸ Updates in the app will offer it.

### [172](https://github.com/toim22/AnyVector/issues/172) icon of program

Ícone; não reproduzido.

> Thanks for the report! The window and the taskbar now use the same icon that Explorer shows for the program, at the right size for your display.
>
> We couldn't reproduce the difference here. If the taskbar still shows another icon after the update, unpin AnyVector and pin it again; if that doesn't help, a screenshot would.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows); Help ▸ Updates in the app will offer it.

### [174](https://github.com/toim22/AnyVector/issues/174) Optimization

Zoom mais leve; pede confirmação.

> Hello, and thanks for the details! Zooming and panning were reworked. While you move the view, heavy drawings are now drawn in the background instead of holding up the window, and AnyVector no longer redraws while nothing happens.
>
> We haven't measured it on a machine like yours. Could you tell us how zooming feels now?
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

### [193](https://github.com/toim22/AnyVector/issues/193) A seta do mouse desaparece no uso do programa

Seta do mouse; não reproduzido (resposta em português).

> Obrigado pelo aviso! Alguns ponteiros do Windows, como a cruz e o cursor de texto, quase somem sobre fundo cinza. O AnyVector agora usa ponteiros próprios, pretos com borda branca, que aparecem sobre qualquer cor.
>
> Não conseguimos reproduzir o problema aqui. Se a seta ainda desaparecer depois da atualização, conte qual ferramenta estava em uso e onde o mouse estava.
>
> Já está disponível no [AnyVector 0.8.0 para Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows); Help ▸ Updates, no próprio programa, oferece a atualização.

### [197](https://github.com/toim22/AnyVector/issues/197) CDR files created or saved in AnyVector cannot be opened in CorelDRAW

`.cdr` para CorelDRAW; não aberto no CorelDRAW.

> Thanks for the report! AnyVector can now write a `.cdr` in CorelDRAW's own format. In File ▸ Save As, choose "CorelDRAW X5 and later (experimental)" under Version. The normal `.cdr` is still AnyVector's own format, which CorelDRAW can't open.
>
> It is marked experimental because we couldn't try it in CorelDRAW itself. Keep an AnyVector copy of your drawing too; a CMX copy is the other way to bring it into CorelDRAW.
>
> It is available now in [AnyVector 0.8.0 for Windows](https://github.com/toim22/AnyVector/releases/tag/v0.8.0-windows) and [AnyVector 0.2.0 for Linux](https://github.com/toim22/AnyVector/releases/tag/v0.2.0-linux); Help ▸ Updates in the app will offer it.

## Sem resposta nova (2)

- [51](https://github.com/toim22/AnyVector/issues/51) macOS: já respondida, continua aberta.
- [170](https://github.com/toim22/AnyVector/issues/170) x86 e Windows XP: não foi feito. Falta você decidir o que responder.
