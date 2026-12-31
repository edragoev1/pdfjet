Edge cases
==========

A paragraph with *italic*, **bold**, ***both***, _under_, __strong__, ~~struck~~, and `code`.
Snake_case_words stay, 2*3*4 too, and **bold _nested italic_ end**.
Escapes: \*not italic\*, \_no\_, \`no code\`, a \\ backslash, &amp; &lt;tag&gt; &copy; &#169; &#x2014; &bogus; &#0; &#55296;.

Hard break with two spaces  
then a backslash\
then <br> and <BR/> inside.

Links: [PDFjet](https://pdfjet.com), [with *emphasis*](https://example.com/a_b), <https://pdfjet.com/forms>, https://example.com/path?q=1&r=2. and (https://example.org/x_(y)) end.
A [bracket] without a link, [empty]() and [spaced](not a url).

Setext two
----------

## ATX with closing ##
### Heading with `code` and [link](https://example.com)
####### Seven is a paragraph
#NoSpace is a paragraph

> A quote with **bold**
> continued lazily
and lazy.
>
> > Nested quote
> > - with a list

- Item one
- Item two with *style*
  continued
- [ ] open task
- [x] done task
- [X] Done task too

1. First
2. Second
   1) nested ordered
   2) another
10. Tenth

7. Starts at seven
8. Eight

* Loose one

* Loose two

+ Plus list

---
***
___

```js
const x = 1;	// a tab
    indented inside fence
```

~~~
tilde fence ```
~~~

    indented code block
	tab-indented code

| Left | Center | Right | Default |
|:-----|:------:|------:|---------|
| a | b | c | d |
| *em* | `co\|de` | 3.14 | **bold** |
| line<br>break | ✓ done | | trailing |
| short |

Not a table | because
no delimiter

Greek: Καλημέρα κόσμε. Cyrillic: Здравей, свят! Mixed — “quotes” and ‘single’ and …

Supercalifragilisticexpialidociouswordthatgoesonandonandonwithoutanyspacesatalltotestbreakingacrossthewidthofthepage.

中文文本测试，这是一个没有空格的句子，用来测试换行。日本語のテキストも同様です。

![An image that is missing](missing.png)
![SVG not given](nope.svg)

Last line with trailing spaces   
