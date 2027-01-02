// The user guide, built from docs/guide by scripts/build-guide.mjs. Do not edit.
export const GUIDE = {
 "chapters": [
  {
   "title": "Start here",
   "pages": [
    "welcome",
    "the-screen",
    "first-report",
    "files",
    "protect"
   ]
  },
  {
   "title": "Writing",
   "pages": [
    "typing",
    "paragraphs",
    "styles",
    "checking",
    "reviewing",
    "fonts-languages",
    "outline-sections",
    "page-setup",
    "inserting",
    "sidebars",
    "free-layout",
    "references",
    "page-preview",
    "templates",
    "several-documents"
   ]
  },
  {
   "title": "Numbers and tables",
   "pages": [
    "calc-basics",
    "calc-tables",
    "live-values"
   ]
  },
  {
   "title": "Charts",
   "pages": [
    "charts"
   ]
  },
  {
   "title": "Data",
   "pages": [
    "data-sources",
    "data-steps",
    "pivots"
   ]
  },
  {
   "title": "Sharing",
   "pages": [
    "export-pdf",
    "mail-merge",
    "sign-back",
    "agents"
   ]
  },
  {
   "title": "Safety and help",
   "pages": [
    "security",
    "problems"
   ]
  }
 ],
 "context": {
  "document": "typing",
  "publish": "export-pdf",
  "calc": "calc-basics",
  "charts": "charts",
  "data": "data-sources"
 },
 "pages": {
  "welcome": {
   "title": "Welcome to DocuGrid",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid makes reports: board packs, monthly reviews, letters and memos. You write the words, bring in your numbers, add tables and charts, and DocuGrid turns it all into a neat PDF that is ready to print or send."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "You do not need any technical knowledge to use it. This guide starts from the very beginning."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "How to use this guide"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "F1"
       },
       {
        "t": "text",
        "v": " at any time. The guide opens beside your work, at the page for the panel you are in."
       }
      ],
      [
       {
        "t": "text",
        "v": "Or click the "
       },
       {
        "t": "bold",
        "v": "?"
       },
       {
        "t": "text",
        "v": " button at the bottom of the strip of icons on the left."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type a few words in the "
       },
       {
        "t": "bold",
        "v": "Search help"
       },
       {
        "t": "text",
        "v": " box to find a page."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click a picture to see it bigger. Click again, or press "
       },
       {
        "t": "code",
        "v": "Esc"
       },
       {
        "t": "text",
        "v": ", to close it."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The guide stays open while you work, so you can follow the steps as you read them."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Words you will meet"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Report:"
       },
       {
        "t": "text",
        "v": " the document you are making. It is saved as one file that ends in "
       },
       {
        "t": "bold",
        "v": ".dgd"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Block:"
       },
       {
        "t": "text",
        "v": " one piece of the report, such as a paragraph, a heading, a picture or a table."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Heading:"
       },
       {
        "t": "text",
        "v": " a title for a part of the report. Headings make the contents list and the outline."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Section:"
       },
       {
        "t": "text",
        "v": " a run of pages that share the same look, such as the cover or the main body."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Master page:"
       },
       {
        "t": "text",
        "v": " the look of a section's pages: paper size, margins, header and footer."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Sheet and table:"
       },
       {
        "t": "text",
        "v": " in "
       },
       {
        "t": "bold",
        "v": "Tables & Calc"
       },
       {
        "t": "text",
        "v": ", a sheet is a grid of cells, like in Excel. A table is a named block of cells with a header row."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Data source:"
       },
       {
        "t": "text",
        "v": " a file or a pasted list of rows that a report reads its numbers from."
       }
      ],
      [
       {
        "t": "bold",
        "v": "PDF:"
       },
       {
        "t": "text",
        "v": " the finished copy that other people read. DocuGrid's PDFs meet the PDF/A and PDF/UA standards, so they last for years and work with screen readers."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "Your files stay on your computer."
      },
      {
       "t": "text",
       "v": " DocuGrid never sends your reports or data anywhere."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next, take a short tour of the screen."
      }
     ]
    }
   ]
  },
  "the-screen": {
   "title": "Find your way around the screen",
   "blocks": [
    {
     "t": "img",
     "alt": "The DocuGrid window: the top bar, the strip of panel icons on the left, the ribbon, the outline and the page you write on",
     "src": "img/screen-overview.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The top bar"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The bar across the top is always there."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "On the left is the name of the report. "
       },
       {
        "t": "bold",
        "v": "Not saved yet"
       },
       {
        "t": "text",
        "v": " means it has never been saved. A dot (●) before the name means there are changes you have not saved."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Not protected"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Protected"
       },
       {
        "t": "text",
        "v": " shows whether the file is locked with a passphrase. See "
       },
       {
        "t": "link",
        "v": "Lock a report with a passphrase",
        "to": "protect"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "New"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Open"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Save"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Save As"
       },
       {
        "t": "text",
        "v": " work on report files. See "
       },
       {
        "t": "link",
        "v": "Open, save and name your reports",
        "to": "files"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Undo"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Redo"
       },
       {
        "t": "text",
        "v": " step back and forward through your changes."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Refresh All Data"
       },
       {
        "t": "text",
        "v": " reads your numbers again from the files your report uses."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Theme"
       },
       {
        "t": "text",
        "v": " switches the screen between light and dark. The paper always stays white."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Quick Export PDF"
       },
       {
        "t": "text",
        "v": " makes the PDF in one click."
       }
      ],
      [
       {
        "t": "bold",
        "v": "File"
       },
       {
        "t": "text",
        "v": " has the rest: printing, mail merge, the documents in this file, their settings and details, autosave and earlier versions."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The panels on the left"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The strip of icons on the left opens the five panels. Hold the mouse over an icon to see its name."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "bold",
        "v": "Document:"
       },
       {
        "t": "text",
        "v": " where you write the report."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Tables & Calc:"
       },
       {
        "t": "text",
        "v": " sheets of cells and formulas, like Excel."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Charts:"
       },
       {
        "t": "text",
        "v": " every chart in the report."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Data Panel:"
       },
       {
        "t": "text",
        "v": " the files and rows your numbers come from."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Publish:"
       },
       {
        "t": "text",
        "v": " export the PDF or a Word copy, print, and check signed pages."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "At the bottom are "
      },
      {
       "t": "bold",
       "v": "?"
      },
      {
       "t": "text",
       "v": " (this guide) and the lock ("
      },
      {
       "t": "bold",
       "v": "Security"
      },
      {
       "t": "text",
       "v": ")."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The ribbon"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The ribbon is the row of tabs and buttons under the top bar, like in Word or Excel. Each panel has its own ribbon. In the Document panel the tabs are "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Layout"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "References"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Review"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "View"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "One more tab comes up at the end while you work on certain things: "
      },
      {
       "t": "bold",
       "v": "Table"
      },
      {
       "t": "text",
       "v": " when the cursor is in a table, "
      },
      {
       "t": "bold",
       "v": "Picture"
      },
      {
       "t": "text",
       "v": " when a picture is selected and "
      },
      {
       "t": "bold",
       "v": "Chart"
      },
      {
       "t": "text",
       "v": " when a chart is. It goes again when you click elsewhere."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Hold the mouse over a button to see what it does and its keyboard shortcut."
       }
      ],
      [
       {
        "t": "text",
        "v": "To find a command by name, press "
       },
       {
        "t": "code",
        "v": "Alt+Q"
       },
       {
        "t": "text",
        "v": " or click "
       },
       {
        "t": "bold",
        "v": "Search commands"
       },
       {
        "t": "text",
        "v": " at the end of the tabs. Type a few letters, such as "
       },
       {
        "t": "italic",
        "v": "margins"
       },
       {
        "t": "text",
        "v": ", and press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": ". The list says where each button is. A grey line can't be used yet and says why, for example that you must click in a table first."
       }
      ],
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Alt"
       },
       {
        "t": "text",
        "v": " to show a letter on each tab. Press the letter to open that tab."
       }
      ],
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Ctrl+F1"
       },
       {
        "t": "text",
        "v": " to fold the ribbon away and get more room. Press it again to bring it back."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The page and the outline"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In the middle is the page you write on. On its left is the "
      },
      {
       "t": "bold",
       "v": "Outline"
      },
      {
       "t": "text",
       "v": ": a list of the report's sections, headings and blocks. Click a line in the outline to jump to it. In a long report, press "
      },
      {
       "t": "code",
       "v": "Ctrl+G"
      },
      {
       "t": "text",
       "v": " (or "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Go to"
      },
      {
       "t": "text",
       "v": "), type a page number or part of a heading and press "
      },
      {
       "t": "code",
       "v": "Enter"
      },
      {
       "t": "text",
       "v": ". See "
      },
      {
       "t": "link",
       "v": "Organise with the outline and sections",
       "to": "outline-sections"
      },
      {
       "t": "text",
       "v": ". A file with several documents also shows its "
      },
      {
       "t": "bold",
       "v": "Documents"
      },
      {
       "t": "text",
       "v": " panel there. See "
      },
      {
       "t": "link",
       "v": "Keep several documents in one file",
       "to": "several-documents"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "first-report": {
   "title": "Your first report, start to finish",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "This page takes you from an empty page to a finished PDF in about ten minutes. Follow the steps in order."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "1. Start a new report"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "New"
       },
       {
        "t": "text",
        "v": " in the top bar. If the report on screen has changes you have not saved, DocuGrid asks first, so nothing is lost by mistake."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click the grey words "
       },
       {
        "t": "bold",
        "v": "Report title"
       },
       {
        "t": "text",
        "v": " at the top of the page and type a title, for example "
       },
       {
        "t": "italic",
        "v": "Monthly Treasury Review"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "2. Write the first paragraph"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click the line under the title."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type a sentence or two, for example: "
       },
       {
        "t": "italic",
        "v": "Liquidity stayed strong this month."
       }
      ],
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " to start a new paragraph."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "3. Add a heading"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "On a new, empty line, type "
       },
       {
        "t": "code",
        "v": "#"
       },
       {
        "t": "text",
        "v": " and a space. The line turns into a big heading (Heading 1)."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type the heading, for example "
       },
       {
        "t": "italic",
        "v": "Deposits"
       },
       {
        "t": "text",
        "v": ", then press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Write a paragraph under it."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "The first heading in a report must be "
      },
      {
       "t": "bold",
       "v": "Heading 1"
      },
      {
       "t": "text",
       "v": ". Smaller headings (Heading 2, typed as "
      },
      {
       "t": "code",
       "v": "##"
      },
      {
       "t": "text",
       "v": ", and Heading 3, typed as "
      },
      {
       "t": "code",
       "v": "###"
      },
      {
       "t": "text",
       "v": ") go under it. If the first heading is smaller, DocuGrid asks you to change it before it makes the PDF, because screen readers need the headings in order. You can also pick a heading from the style box on the "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab of the ribbon."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "4. Add a list"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "On a new line, type "
       },
       {
        "t": "code",
        "v": "-"
       },
       {
        "t": "text",
        "v": " and a space to start a bullet list, or "
       },
       {
        "t": "code",
        "v": "1."
       },
       {
        "t": "text",
        "v": " and a space for a numbered list."
       }
      ],
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " after each item. Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " twice to end the list."
       }
      ]
     ]
    },
    {
     "t": "img",
     "alt": "A short report with a title, a paragraph, a heading and a bullet list",
     "src": "img/first-report.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "5. Save it"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Ctrl+S"
       },
       {
        "t": "text",
        "v": ", or click "
       },
       {
        "t": "bold",
        "v": "Save"
       },
       {
        "t": "text",
        "v": " in the top bar."
       }
      ],
      [
       {
        "t": "text",
        "v": "The first time, Windows asks where to save the file and what to call it. Pick a folder, type a name and click "
       },
       {
        "t": "bold",
        "v": "Save"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "The name in the top bar changes to your file's name. The dot (●) goes away until you change something again."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "6. Make the PDF"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Quick Export PDF"
       },
       {
        "t": "text",
        "v": " at the top right."
       }
      ],
      [
       {
        "t": "text",
        "v": "DocuGrid opens the "
       },
       {
        "t": "bold",
        "v": "Publish"
       },
       {
        "t": "text",
        "v": " panel and checks the report. Windows asks where to save the PDF. Pick a folder and click "
       },
       {
        "t": "bold",
        "v": "Save"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "When it is done, the panel says "
       },
       {
        "t": "bold",
        "v": "Saved"
       },
       {
        "t": "text",
        "v": " with the file name and the number of pages."
       }
      ]
     ]
    },
    {
     "t": "img",
     "alt": "The Publish panel after an export, with the pages shown on the right",
     "src": "img/publish.jpg"
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "That is a whole report. The next pages explain each part in more detail, starting with "
      },
      {
       "t": "link",
       "v": "Open, save and name your reports",
       "to": "files"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "files": {
   "title": "Open, save and name your reports",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Each report is one file whose name ends in "
      },
      {
       "t": "bold",
       "v": ".dgd"
      },
      {
       "t": "text",
       "v": ". The file holds everything: the words, the pictures, the tables and charts, and a copy of the data they use. You can copy it, email it or keep it in a shared folder like any other file."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The top bar with the report's name, its protection and the New, Open, Save and Save As buttons",
     "src": "img/files-topbar.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Save your work"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Save"
       },
       {
        "t": "text",
        "v": " ("
       },
       {
        "t": "code",
        "v": "Ctrl+S"
       },
       {
        "t": "text",
        "v": ") keeps your changes in the same file. The first time, Windows asks for a folder and a name."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Save As"
       },
       {
        "t": "text",
        "v": " ("
       },
       {
        "t": "code",
        "v": "Ctrl+Shift+S"
       },
       {
        "t": "text",
        "v": ") saves a copy under a new name or in another folder. From then on you are working on the new copy."
       }
      ],
      [
       {
        "t": "text",
        "v": "A dot (●) before the name in the top bar means there are changes you have not saved. Hold the mouse over the name to see "
       },
       {
        "t": "bold",
        "v": "Unsaved changes"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "All changes saved"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "File"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Autosave"
      },
      {
       "t": "text",
       "v": " saves a report that has a file by itself, about every two minutes. It is off until you turn it on. If someone else changed the file in the meantime, autosave stops and tells you."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "If DocuGrid closed unexpectedly"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid keeps a copy of unsaved changes every two minutes or so, even with Autosave off. After a crash or a power cut, start it again: "
      },
      {
       "t": "bold",
       "v": "Recovered reports"
      },
      {
       "t": "text",
       "v": " lists what was not saved. Click "
      },
      {
       "t": "bold",
       "v": "Open"
      },
      {
       "t": "text",
       "v": ", look at the report, and save it. A protected report still asks for its passphrase."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Go back to an earlier version"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A report can keep earlier versions of itself in its own file. Click "
      },
      {
       "t": "bold",
       "v": "File"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Version history"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Keep one now:"
       },
       {
        "t": "text",
        "v": " type a name, such as "
       },
       {
        "t": "italic",
        "v": "Sent to the board"
       },
       {
        "t": "text",
        "v": ", and click "
       },
       {
        "t": "bold",
        "v": "Keep this version"
       },
       {
        "t": "text",
        "v": ". Then save the report."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Keep one when you save:"
       },
       {
        "t": "text",
        "v": " tick the box, and each save keeps a version, up to one an hour. The newest 30 of these stay."
       }
      ],
      [
       {
        "t": "bold",
        "v": "See what changed:"
       },
       {
        "t": "text",
        "v": " click "
       },
       {
        "t": "bold",
        "v": "Compare"
       },
       {
        "t": "text",
        "v": " beside a version. Words taken out are struck through and new words are underlined. Changed cells in Tables & Calc are listed below. Pick another version in the list at the top to compare the two."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Go back:"
       },
       {
        "t": "text",
        "v": " click "
       },
       {
        "t": "bold",
        "v": "Go back to it"
       },
       {
        "t": "text",
        "v": ", then save. The report as it was is kept as a version first, so you can return to it. "
       },
       {
        "t": "code",
        "v": "Ctrl+Z"
       },
       {
        "t": "text",
        "v": " does not go back past this point."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "Versions travel with the file."
      },
      {
       "t": "text",
       "v": " Anyone you give the .dgd file to can open its versions. Click "
      },
      {
       "t": "bold",
       "v": "Delete all versions"
      },
      {
       "t": "text",
       "v": " and save before you share it, if they should not see them. PDF and Word copies never have them."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The size of a report"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A report that uses a font from your PC holds a copy of it with only the letters that the report uses, about 30 to 50 KB for each style of most fonts. A report saved by an older DocuGrid gets smaller when you save it again on a PC that has its fonts."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Layout"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Fonts in the file"
      },
      {
       "t": "text",
       "v": " shows how each font is held, and can keep whole fonts for others to write with. See "
      },
      {
       "t": "link",
       "v": "Fonts, Bangla and Arabic",
       "to": "fonts-languages"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Photos are made smaller when you add them, to what the page can show. "
      },
      {
       "t": "bold",
       "v": "Layout"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Pictures in the file"
      },
      {
       "t": "text",
       "v": " can keep them in full. See "
      },
      {
       "t": "link",
       "v": "Add pictures",
       "to": "inserting"
      },
      {
       "t": "text",
       "v": ". Pictures in reports that you made before stay as they are. To make such a report smaller, delete a large photo and add it again."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "Older versions."
      },
      {
       "t": "text",
       "v": " A report with "
      },
      {
       "t": "bold",
       "v": "Keep full pictures"
      },
      {
       "t": "text",
       "v": " ticked does not open in an older DocuGrid either; untick it and save. A report that was saved with a font from your PC by this version does not open in an older DocuGrid, which says that the file has an unknown part. Nothing happens to the file. Reports that use only the Noto fonts open in both."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Title, author and keywords"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "File"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Document details"
      },
      {
       "t": "text",
       "v": " sets the title, author, subject and keywords that people see in the properties of the PDF and the Word copy."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Open a report"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Open"
       },
       {
        "t": "text",
        "v": " ("
       },
       {
        "t": "code",
        "v": "Ctrl+O"
       },
       {
        "t": "text",
        "v": ")."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick the .dgd file and click "
       },
       {
        "t": "bold",
        "v": "Open"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "If the report on screen has unsaved changes, DocuGrid asks first. Click "
       },
       {
        "t": "bold",
        "v": "Cancel"
       },
       {
        "t": "text",
        "v": " to go back and save them, or "
       },
       {
        "t": "bold",
        "v": "Continue"
       },
       {
        "t": "text",
        "v": " to open the other file and lose them."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The reports you used last are listed on the empty page that DocuGrid starts with, and under "
      },
      {
       "t": "bold",
       "v": "Recent"
      },
      {
       "t": "text",
       "v": " beside "
      },
      {
       "t": "bold",
       "v": "Open"
      },
      {
       "t": "text",
       "v": ". The ✕ beside one takes it off the list and leaves the file where it is."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If the file is protected, DocuGrid asks for its passphrase. See "
      },
      {
       "t": "link",
       "v": "Lock a report with a passphrase",
       "to": "protect"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If the report reads numbers from files on your computer, a yellow bar may appear under the top bar. Nothing is read from those files until you click "
      },
      {
       "t": "bold",
       "v": "Review"
      },
      {
       "t": "text",
       "v": " and allow them. This keeps you safe when someone sends you a report."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Start a new report"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "New"
      },
      {
       "t": "text",
       "v": " ("
      },
      {
       "t": "code",
       "v": "Ctrl+N"
      },
      {
       "t": "text",
       "v": "). You get an empty report called "
      },
      {
       "t": "bold",
       "v": "Untitled report"
      },
      {
       "t": "text",
       "v": ". It has no file until you save it."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Undo a change"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Undo"
       },
       {
        "t": "text",
        "v": " ("
       },
       {
        "t": "code",
        "v": "Ctrl+Z"
       },
       {
        "t": "text",
        "v": ") takes back your last change, whatever it was: text, a cell, a chart, the look, data or a document of the file. Press it again to go further back."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Redo"
       },
       {
        "t": "text",
        "v": " ("
       },
       {
        "t": "code",
        "v": "Ctrl+Y"
       },
       {
        "t": "text",
        "v": ") puts back what you undid."
       }
      ],
      [
       {
        "t": "text",
        "v": "Hold the mouse over "
       },
       {
        "t": "bold",
        "v": "Undo"
       },
       {
        "t": "text",
        "v": " to see what it will take back. When that isn't in the text, a message says what was undone."
       }
      ],
      [
       {
        "t": "text",
        "v": "A change of font, size or colour is taken back by itself, also right after typing. That goes for the "
       },
       {
        "t": "bold",
        "v": "Document font"
       },
       {
        "t": "text",
        "v": " too."
       }
      ],
      [
       {
        "t": "text",
        "v": "If your last change also changed text in another document of the file, and you typed there since, "
       },
       {
        "t": "bold",
        "v": "Undo"
       },
       {
        "t": "text",
        "v": " asks you to open that document first."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Undo"
      },
      {
       "t": "text",
       "v": " goes back as far as when you opened the file, and up to 100 steps for changes outside the text. It does not take back a passphrase, versions you kept or deleted, or emptying the SQL history. The sign-back studio has its own "
      },
      {
       "t": "bold",
       "v": "Undo stroke"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "protect": {
   "title": "Lock a report with a passphrase",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A protected report is locked with a passphrase. Without it, the file cannot be opened or read by anyone, even if they copy it. Use this for reports with private figures."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "Nobody can get a lost passphrase back."
      },
      {
       "t": "text",
       "v": " Not you, not your IT team, and not DocuGrid. Keep it somewhere safe, such as your company's password manager."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Protect a report"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Not protected"
       },
       {
        "t": "text",
        "v": " in the top bar, or the lock icon at the bottom of the left strip."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Protect with a passphrase…"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Generate"
       },
       {
        "t": "text",
        "v": " to get a passphrase of eight random words, or type your own."
       }
      ],
      [
       {
        "t": "text",
        "v": "Watch the bar under the box. It must say "
       },
       {
        "t": "bold",
        "v": "Strong enough"
       },
       {
        "t": "text",
        "v": " before you can go on. A good passphrase is long: several unrelated words are stronger and easier to remember than a short word with symbols."
       }
      ],
      [
       {
        "t": "text",
        "v": "Copy the passphrase to a safe place now."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Protect"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Save the report ("
       },
       {
        "t": "code",
        "v": "Ctrl+S"
       },
       {
        "t": "text",
        "v": "). The file is locked from this save on, and the top bar says "
       },
       {
        "t": "bold",
        "v": "Protected"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "img",
     "alt": "The Protect this report box, with a generated passphrase and the strength bar",
     "src": "img/protect.jpg"
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "A keyfile for extra safety"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Tick "
      },
      {
       "t": "bold",
       "v": "Also require a keyfile"
      },
      {
       "t": "text",
       "v": " before you click "
      },
      {
       "t": "bold",
       "v": "Protect"
      },
      {
       "t": "text",
       "v": ", and pick where to save the keyfile. After that, the report opens only with both the passphrase and the keyfile. Keep the keyfile apart from the report, for example on a USB stick. If you lose either one, the report is lost."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Open a protected report"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Open the file as usual."
       }
      ],
      [
       {
        "t": "text",
        "v": "DocuGrid shows "
       },
       {
        "t": "bold",
        "v": "This report is protected"
       },
       {
        "t": "text",
        "v": ". Type the passphrase."
       }
      ],
      [
       {
        "t": "text",
        "v": "If the file also needs its keyfile, tick "
       },
       {
        "t": "bold",
        "v": "This file also needs its keyfile"
       },
       {
        "t": "text",
        "v": ". You will be asked to pick it."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Unlock"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If the passphrase is wrong, DocuGrid says so and you can try again."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Remove the protection"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Open the report and unlock it."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Protected"
       },
       {
        "t": "text",
        "v": " in the top bar."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Remove protection"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Save the report. From this save on, the file opens without a passphrase."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Copies and versions"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The copies that DocuGrid keeps in case of a crash are locked with the same passphrase. So are the earlier versions in the file. See "
      },
      {
       "t": "link",
       "v": "Open, save and name your reports",
       "to": "files"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The security list"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The box that opens from the lock also lists how DocuGrid keeps your work safe on this computer, with a ✓ for each part that is on. You do not need to change anything there. If a line has a ✕ or a !, your IT team may want to know."
      }
     ]
    }
   ]
  },
  "typing": {
   "title": "Type and format text",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click anywhere on the page and type. Each paragraph you type is one block. Press "
      },
      {
       "t": "code",
       "v": "Enter"
      },
      {
       "t": "text",
       "v": " for a new paragraph, or "
      },
      {
       "t": "code",
       "v": "Shift+Enter"
      },
      {
       "t": "text",
       "v": " for a new line inside the same paragraph."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The Home tab of the ribbon, with the style, font and size boxes and the formatting buttons",
     "src": "img/home-ribbon.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The pages and the classic editor"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid opens your report on its real pages, laid out exactly as the PDF will be. Click on a page to put the blinking cursor there. To select text, drag over it, or click where it starts and hold "
      },
      {
       "t": "code",
       "v": "Shift"
      },
      {
       "t": "text",
       "v": " while you click where it ends. A selection can run from one page to the next."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The keyboard works on the pages too:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "The arrow keys move the cursor one letter or one line. On the last line of a page, the down arrow goes on to the next page; at the bottom of a column, to the top of the next column."
       }
      ],
      [
       {
        "t": "code",
        "v": "Ctrl"
       },
       {
        "t": "text",
        "v": " with the left or right arrow moves one word."
       }
      ],
      [
       {
        "t": "code",
        "v": "Page Up"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "code",
        "v": "Page Down"
       },
       {
        "t": "text",
        "v": " move the cursor one page up or down, at the same height on the page."
       }
      ],
      [
       {
        "t": "code",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "code",
        "v": "End"
       },
       {
        "t": "text",
        "v": " go to the start and end of the line. "
       },
       {
        "t": "code",
        "v": "Ctrl+Home"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "code",
        "v": "Ctrl+End"
       },
       {
        "t": "text",
        "v": " go to the start and end of the report."
       }
      ],
      [
       {
        "t": "text",
        "v": "Hold "
       },
       {
        "t": "code",
        "v": "Shift"
       },
       {
        "t": "text",
        "v": " with any of these keys to select as you move. "
       },
       {
        "t": "code",
        "v": "Ctrl+A"
       },
       {
        "t": "text",
        "v": " selects the whole report."
       }
      ],
      [
       {
        "t": "code",
        "v": "Ctrl+C"
       },
       {
        "t": "text",
        "v": " copies the selected text, one line for each paragraph, ready to paste into an email or another program."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "You can type straight onto the pages in ordinary paragraphs and headings: letters appear where the cursor is, "
      },
      {
       "t": "code",
       "v": "Backspace"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "code",
       "v": "Delete"
      },
      {
       "t": "text",
       "v": " remove them, and typing over a selection replaces it. "
      },
      {
       "t": "code",
       "v": "Enter"
      },
      {
       "t": "text",
       "v": " starts a new paragraph and "
      },
      {
       "t": "code",
       "v": "Shift+Enter"
      },
      {
       "t": "text",
       "v": " a new line, and an empty line shows on the page (and in the PDF) with room for the cursor. "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " undoes and "
      },
      {
       "t": "code",
       "v": "Ctrl+Y"
      },
      {
       "t": "text",
       "v": " redoes, "
      },
      {
       "t": "code",
       "v": "Ctrl+X"
      },
      {
       "t": "text",
       "v": " cuts the selected text and "
      },
      {
       "t": "code",
       "v": "Ctrl+V"
      },
      {
       "t": "text",
       "v": " pastes."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "You can type in a table's cells on the pages too. A table shows a table from Tables & Calc, so the cells are Calc's: click a cell and type, and a small box opens over it; press "
      },
      {
       "t": "code",
       "v": "Enter"
      },
      {
       "t": "text",
       "v": " (or "
      },
      {
       "t": "code",
       "v": "Tab"
      },
      {
       "t": "text",
       "v": ") to put what you typed into the cell, or "
      },
      {
       "t": "code",
       "v": "Escape"
      },
      {
       "t": "text",
       "v": " to leave it as it was. To change what a cell holds rather than start afresh, press "
      },
      {
       "t": "code",
       "v": "F2"
      },
      {
       "t": "text",
       "v": " or double-click it: a formula shows with its "
      },
      {
       "t": "code",
       "v": "="
      },
      {
       "t": "text",
       "v": ". (A double-click on a figure of a pivot table shows the rows behind it instead.) "
      },
      {
       "t": "code",
       "v": "Tab"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "code",
       "v": "Shift+Tab"
      },
      {
       "t": "text",
       "v": " step from cell to cell, "
      },
      {
       "t": "code",
       "v": "Enter"
      },
      {
       "t": "text",
       "v": " goes down a row, "
      },
      {
       "t": "code",
       "v": "Delete"
      },
      {
       "t": "text",
       "v": " empties a cell, and "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " undoes a cell change. Column names, and a cell's look (bold, colours, borders, alignment), are changed in Tables & Calc."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To change an equation, a live value, a footnote or a link on the pages, double-click it: its own box opens, as in the classic editor. With the caret in a link, "
      },
      {
       "t": "code",
       "v": "Ctrl+K"
      },
      {
       "t": "text",
       "v": " opens the link's box too."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A few things can't be done on the pages yet, such as changing a contents list. For those, DocuGrid switches to the classic editor with the cursor at the same place, and your typing carries on there. A note at the top says so; click "
      },
      {
       "t": "bold",
       "v": "Back to pages"
      },
      {
       "t": "text",
       "v": " in it to go back. To work in the classic editor from the start, click "
      },
      {
       "t": "bold",
       "v": "View"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Classic editor"
      },
      {
       "t": "text",
       "v": ". DocuGrid remembers which of the two you picked there and starts with it next time. "
      },
      {
       "t": "bold",
       "v": "View"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Pages"
      },
      {
       "t": "text",
       "v": " goes back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Pick a style for the paragraph"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The style box on the "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab sets what a paragraph is:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Normal:"
       },
       {
        "t": "text",
        "v": " ordinary text."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Heading 1"
       },
       {
        "t": "text",
        "v": " to "
       },
       {
        "t": "bold",
        "v": "Heading 6:"
       },
       {
        "t": "text",
        "v": " titles for the parts of your report, from biggest to smallest. Use them in order: Heading 2 sits under Heading 1."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Callout:"
       },
       {
        "t": "text",
        "v": " a highlighted note that stands out from the text."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Quote:"
       },
       {
        "t": "text",
        "v": " words quoted from someone else."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Typing shortcuts work too. At the start of an empty line, type "
      },
      {
       "t": "code",
       "v": "#"
      },
      {
       "t": "text",
       "v": " and a space for Heading 1, "
      },
      {
       "t": "code",
       "v": "##"
      },
      {
       "t": "text",
       "v": " for Heading 2, and so on up to "
      },
      {
       "t": "code",
       "v": "######"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "You can add styles of your own to the box: see "
      },
      {
       "t": "link",
       "v": "Styles and the look of the whole report",
       "to": "styles"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "Start with Heading 1."
      },
      {
       "t": "text",
       "v": " The first heading in the report must be Heading 1, or the PDF cannot be made. After that, do not skip a level: a Heading 3 goes under a Heading 2. Use headings, not just big bold text: headings make the outline and the PDF's bookmarks, and screen readers use them to find their way."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make words bold, italic or coloured"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Select the words: drag over them with the mouse, or hold "
       },
       {
        "t": "code",
        "v": "Shift"
       },
       {
        "t": "text",
        "v": " and use the arrow keys."
       }
      ],
      [
       {
        "t": "text",
        "v": "A small bar appears above them. Click a button on it, or use the ribbon:"
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "B"
       },
       {
        "t": "text",
        "v": " bold ("
       },
       {
        "t": "code",
        "v": "Ctrl+B"
       },
       {
        "t": "text",
        "v": "), "
       },
       {
        "t": "bold",
        "v": "I"
       },
       {
        "t": "text",
        "v": " italic ("
       },
       {
        "t": "code",
        "v": "Ctrl+I"
       },
       {
        "t": "text",
        "v": "), "
       },
       {
        "t": "bold",
        "v": "U"
       },
       {
        "t": "text",
        "v": " underline ("
       },
       {
        "t": "code",
        "v": "Ctrl+U"
       },
       {
        "t": "text",
        "v": "), "
       },
       {
        "t": "bold",
        "v": "S"
       },
       {
        "t": "text",
        "v": " strikethrough."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "A▾"
       },
       {
        "t": "text",
        "v": " text colour and "
       },
       {
        "t": "bold",
        "v": "▮▾"
       },
       {
        "t": "text",
        "v": " highlight. Pick a colour from your report's palette."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "✕"
       },
       {
        "t": "text",
        "v": " removes all formatting from the selected words."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Lists"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Type "
       },
       {
        "t": "code",
        "v": "-"
       },
       {
        "t": "text",
        "v": " and a space for a bullet list, or "
       },
       {
        "t": "code",
        "v": "1."
       },
       {
        "t": "text",
        "v": " and a space for a numbered list. Or click the list buttons on the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab."
       }
      ],
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " for the next item. Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " on an empty item to end the list."
       }
      ],
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Tab"
       },
       {
        "t": "text",
        "v": " at the start of an item to put it under the one above, and "
       },
       {
        "t": "code",
        "v": "Shift+Tab"
       },
       {
        "t": "text",
        "v": " to bring it out again."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "1.a▾"
       },
       {
        "t": "text",
        "v": " for other marks: a), i., 1.1, dashes, ticks or a sign of your own. They count for the level the cursor is in."
       }
      ],
      [
       {
        "t": "text",
        "v": "The same menu has "
       },
       {
        "t": "bold",
        "v": "Start at…"
       },
       {
        "t": "text",
        "v": " for the first number, and "
       },
       {
        "t": "bold",
        "v": "Continue the list above"
       },
       {
        "t": "text",
        "v": " to go on counting after a paragraph in between."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Line up a paragraph or heading"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Use the four buttons on the "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab, or the keys: left ("
      },
      {
       "t": "code",
       "v": "Ctrl+L"
      },
      {
       "t": "text",
       "v": "), centre ("
      },
      {
       "t": "code",
       "v": "Ctrl+E"
      },
      {
       "t": "text",
       "v": "), right ("
      },
      {
       "t": "code",
       "v": "Ctrl+R"
      },
      {
       "t": "text",
       "v": ") or justified ("
      },
      {
       "t": "code",
       "v": "Ctrl+J"
      },
      {
       "t": "text",
       "v": "), where both edges are straight. In Arabic text, left and right change places."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Line spacing, indents, tab stops and borders are in "
      },
      {
       "t": "link",
       "v": "Spacing, tabs and borders of a paragraph",
       "to": "paragraphs"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Add a link"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Select the words."
       }
      ],
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Ctrl+K"
       },
       {
        "t": "text",
        "v": ", or click the link button."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type the address. It must start with https:// or mailto: and click "
       },
       {
        "t": "bold",
        "v": "OK"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In the PDF, readers can click the words to open the link. In DocuGrid, clicking a link shows the address first and asks before opening it."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Paste from Word, Excel or a web page"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "code",
       "v": "Ctrl+V"
      },
      {
       "t": "text",
       "v": " keeps the look of what you copied: headings, lists, tables and pictures come in too. A table's cells go to "
      },
      {
       "t": "bold",
       "v": "Tables & Calc"
      },
      {
       "t": "text",
       "v": ", so its numbers can be used there. Click "
      },
      {
       "t": "bold",
       "v": "Paste options"
      },
      {
       "t": "text",
       "v": " after a paste to match the report's style or to keep only the text. "
      },
      {
       "t": "code",
       "v": "Ctrl+Shift+V"
      },
      {
       "t": "text",
       "v": " pastes plain text straight away."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Work faster"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Move words:"
       },
       {
        "t": "text",
        "v": " select them and drag them to their new place. Hold "
       },
       {
        "t": "code",
        "v": "Ctrl"
       },
       {
        "t": "text",
        "v": " as you let go to copy them."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Change case:"
       },
       {
        "t": "text",
        "v": " select words and press "
       },
       {
        "t": "code",
        "v": "Shift+F3"
       },
       {
        "t": "text",
        "v": ", once or more, for first letters, all capitals or small letters."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Copy a look:"
       },
       {
        "t": "text",
        "v": " click in text that looks right, click "
       },
       {
        "t": "bold",
        "v": "Format painter"
       },
       {
        "t": "text",
        "v": " on the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab, then select the text that should look the same. Double-click the button to do several."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Keep standard paragraphs:"
       },
       {
        "t": "text",
        "v": " select a paragraph such as a disclaimer, then "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Saved text"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Save the selected text"
       },
       {
        "t": "text",
        "v": ". Pick it from the same menu whenever you need it."
       }
      ],
      [
       {
        "t": "bold",
        "v": "See hidden marks:"
       },
       {
        "t": "text",
        "v": " press "
       },
       {
        "t": "code",
        "v": "Ctrl+Shift+8"
       },
       {
        "t": "text",
        "v": " to show spaces, paragraph ends and breaks. They are never printed."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Take back a change"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Press "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " to undo and "
      },
      {
       "t": "code",
       "v": "Ctrl+Y"
      },
      {
       "t": "text",
       "v": " to redo. Typing is undone in bursts: one undo takes back what you typed since your last short pause."
      }
     ]
    }
   ]
  },
  "paragraphs": {
   "title": "Spacing, tabs and borders of a paragraph",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "These settings belong to the paragraphs you select, or to the one the cursor is in."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Space and indents"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "The "
       },
       {
        "t": "bold",
        "v": "↕"
       },
       {
        "t": "text",
        "v": " button on the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab sets the line spacing, and adds or removes space above and below."
       }
      ],
      [
       {
        "t": "bold",
        "v": "⇥"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "⇤"
       },
       {
        "t": "text",
        "v": " move the paragraph in and out."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Paragraph window"
       },
       {
        "t": "text",
        "v": ", in the "
       },
       {
        "t": "bold",
        "v": "↕"
       },
       {
        "t": "text",
        "v": " menu, has everything in one place: space, indents, a first line further in or hanging, and all that follows on this page. It changes only what you touch."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A new paragraph made with "
      },
      {
       "t": "code",
       "v": "Enter"
      },
      {
       "t": "text",
       "v": " keeps the settings of the one before."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Tab stops and the ruler"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "code",
       "v": "Tab"
      },
      {
       "t": "text",
       "v": " in a paragraph moves on to the next tab stop. Without stops of your own, there is one every 12.7 mm, as in Word."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click in the paragraph. The ruler shows over its page ("
       },
       {
        "t": "bold",
        "v": "View"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Ruler"
       },
       {
        "t": "text",
        "v": " hides the rulers)."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click the ruler to add a stop. The small button in the page's corner picks the kind: left, centre, right or decimal point."
       }
      ],
      [
       {
        "t": "text",
        "v": "Drag a stop to move it, or down off the ruler to remove it."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Double-click a stop to give it dots, dashes or a line that lead up to it, as in a price list."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Keep text together"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In the "
      },
      {
       "t": "bold",
       "v": "Paragraph window"
      },
      {
       "t": "text",
       "v": ", under "
      },
      {
       "t": "bold",
       "v": "Page flow"
      },
      {
       "t": "text",
       "v": ":"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Keep with next:"
       },
       {
        "t": "text",
        "v": " the paragraph goes to the next page with the one after it."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Keep lines together:"
       },
       {
        "t": "text",
        "v": " it is never split over two pages."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Start on a new page:"
       },
       {
        "t": "text",
        "v": " it always starts a page."
       }
      ],
      [
       {
        "t": "bold",
        "v": "No single lines:"
       },
       {
        "t": "text",
        "v": " no line of it stands alone at the top or foot of a page."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Borders, shading and dividers"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In the "
      },
      {
       "t": "bold",
       "v": "Paragraph window"
      },
      {
       "t": "text",
       "v": ", under "
      },
      {
       "t": "bold",
       "v": "Border and shading"
      },
      {
       "t": "text",
       "v": ", pick the sides, the line and its colour, and tick "
      },
      {
       "t": "bold",
       "v": "Shade it"
      },
      {
       "t": "text",
       "v": " for a colour behind the text. For a line across the page, click "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Divider"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Small letters, large letters"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Superscript and subscript:"
       },
       {
        "t": "text",
        "v": " select the letters and click "
       },
       {
        "t": "bold",
        "v": "x²"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "x₂"
       },
       {
        "t": "text",
        "v": ", or press "
       },
       {
        "t": "code",
        "v": "Ctrl+Shift+="
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "Ctrl+="
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Small capitals and letter spacing:"
       },
       {
        "t": "text",
        "v": " select the words and click "
       },
       {
        "t": "bold",
        "v": "Aᴀ"
       },
       {
        "t": "text",
        "v": " on the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Large first letter:"
       },
       {
        "t": "text",
        "v": " the same menu makes the first letter two to six lines tall."
       }
      ]
     ]
    }
   ]
  },
  "styles": {
   "title": "Styles and the look of the whole report",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "There are two ways to change how much of the report looks at once: the "
      },
      {
       "t": "bold",
       "v": "Report look"
      },
      {
       "t": "text",
       "v": " for all of it, and styles of your own for the texts you give them to."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Change the look of the whole report"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Layout"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Report look"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click a ready-made look, such as "
       },
       {
        "t": "bold",
        "v": "Green"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Large print"
       },
       {
        "t": "text",
        "v": ", or set the sizes and colours yourself. The sample shows what you have."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Apply"
       },
       {
        "t": "text",
        "v": ". "
       },
       {
        "t": "code",
        "v": "Ctrl+Z"
       },
       {
        "t": "text",
        "v": " takes it back."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The window sets the size of the text, the sizes of the headings, and the colours of text, headings, links and callouts. Text that has a size or colour of its own keeps it. Headings 4 to 6 follow Heading 3, unless you tick "
      },
      {
       "t": "bold",
       "v": "Set Headings 4 to 6 too"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Untick "
      },
      {
       "t": "bold",
       "v": "Number the headings"
      },
      {
       "t": "text",
       "v": " for headings without 1, 1.1 and 1.1.1. A Word copy never has these numbers."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The font of the whole report is beside it, under "
      },
      {
       "t": "bold",
       "v": "Document font"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make a style of your own"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A style is a look with a name. When you change the style, all the text that uses it changes too."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Make one paragraph look right, and leave the cursor in it."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Styles…"
       },
       {
        "t": "text",
        "v": " on the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab, then "
       },
       {
        "t": "bold",
        "v": "New style for paragraphs…"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Give it a name. The window is filled in with the look of your paragraph: change what you like."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Make it"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "New style for words…"
      },
      {
       "t": "text",
       "v": " makes one for words inside a paragraph, such as names of products."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Use, change or delete a style"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Use it:"
       },
       {
        "t": "text",
        "v": " put the cursor in a paragraph, or select words, and pick the style in the style box on the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab. Your styles are under the built-in ones."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Change it:"
       },
       {
        "t": "text",
        "v": " click "
       },
       {
        "t": "bold",
        "v": "Styles…"
       },
       {
        "t": "text",
        "v": ", then "
       },
       {
        "t": "bold",
        "v": "Change…"
       },
       {
        "t": "text",
        "v": " beside it."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Delete it:"
       },
       {
        "t": "text",
        "v": " click "
       },
       {
        "t": "bold",
        "v": "Delete…"
       },
       {
        "t": "text",
        "v": " beside it. The text stays and looks as it would without the style."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "What you set on a paragraph or on words yourself goes over the style. In a Word copy, your styles are in Word's own list of styles."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "Tip: Styles are kept in the report and in templates. Make a template with your styles and every new report starts with them."
      }
     ]
    }
   ]
  },
  "checking": {
   "title": "Find, check and correct your text",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid can find any words in the report, count them, and point out spelling and grammar mistakes as you write. All of it happens on your PC: no text is sent anywhere."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Find and replace"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Press "
       },
       {
        "t": "code",
        "v": "Ctrl+F"
       },
       {
        "t": "text",
        "v": ". A bar opens at the top. Type what you are looking for."
       }
      ],
      [
       {
        "t": "text",
        "v": "Every match turns yellow, and the bar says how many there are. Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " for the next one and "
       },
       {
        "t": "code",
        "v": "Shift+Enter"
       },
       {
        "t": "text",
        "v": " for the one before."
       }
      ],
      [
       {
        "t": "text",
        "v": "To change words, press "
       },
       {
        "t": "code",
        "v": "Ctrl+H"
       },
       {
        "t": "text",
        "v": ". Type the new words, then click "
       },
       {
        "t": "bold",
        "v": "Replace"
       },
       {
        "t": "text",
        "v": " for the current match or "
       },
       {
        "t": "bold",
        "v": "Replace all"
       },
       {
        "t": "text",
        "v": " for every one."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Match case"
      },
      {
       "t": "text",
       "v": " tells capitals from small letters, and "
      },
      {
       "t": "bold",
       "v": "Whole words"
      },
      {
       "t": "text",
       "v": " leaves out matches inside longer words. "
      },
      {
       "t": "bold",
       "v": "Replace all"
      },
      {
       "t": "text",
       "v": " is one step: "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " brings everything back. Live values and table cells come from your numbers, so Replace leaves them alone and the bar says how many it found there."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Spelling"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A red line under a word means that it is not in the English, Bangla or Arabic dictionary. Right-click the word to:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "pick the right spelling;"
       }
      ],
      [
       {
        "t": "bold",
        "v": "Add to my dictionary"
       },
       {
        "t": "text",
        "v": ", for names and terms you use often;"
       }
      ],
      [
       {
        "t": "bold",
        "v": "Ignore all"
       },
       {
        "t": "text",
        "v": ", until you close DocuGrid."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "code",
       "v": "F7"
      },
      {
       "t": "text",
       "v": " goes from one mistake to the next. The "
      },
      {
       "t": "bold",
       "v": "Spelling"
      },
      {
       "t": "text",
       "v": " group on the "
      },
      {
       "t": "bold",
       "v": "Review"
      },
      {
       "t": "text",
       "v": " tab turns checking on and off and shows your dictionary."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Grammar"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A blue line marks a likely slip in English, such as "
      },
      {
       "t": "italic",
       "v": "an loan"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "italic",
       "v": "the the"
      },
      {
       "t": "text",
       "v": ". Right-click it to see what is wrong and to fix it. If one kind of check is not useful to you, pick "
      },
      {
       "t": "bold",
       "v": "Stop checking for this"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Checking options"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Review"
      },
      {
       "t": "text",
       "v": " tab turns grammar on or off, and chooses British English, American English or both."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "The check finds common slips, not every mistake. Read important reports once more yourself."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "AutoCorrect"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "While you type, straight quotes turn curly and "
      },
      {
       "t": "code",
       "v": "--"
      },
      {
       "t": "text",
       "v": " turns into a dash. Click "
      },
      {
       "t": "bold",
       "v": "AutoCorrect"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Review"
      },
      {
       "t": "text",
       "v": " tab to turn this off, or to add short forms of your own: with the line "
      },
      {
       "t": "code",
       "v": "bb = Bangladesh Bank"
      },
      {
       "t": "text",
       "v": ", typing "
      },
      {
       "t": "code",
       "v": "bb"
      },
      {
       "t": "text",
       "v": " and a space writes the full name. If a correction is not what you want, press "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " once."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Count pages and words"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The bar at the bottom of the window shows the pages, words and characters. Select some text to count only that part."
      }
     ]
    }
   ]
  },
  "reviewing": {
   "title": "Comments and track changes",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Others can comment on your report and suggest changes, and you decide what stays. Everything here is on the "
      },
      {
       "t": "bold",
       "v": "Review"
      },
      {
       "t": "text",
       "v": " tab of the ribbon in the Document panel."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Comments"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Select the words you want to say something about."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "New comment"
       },
       {
        "t": "text",
        "v": ", or press "
       },
       {
        "t": "code",
        "v": "Ctrl+Alt+M"
       },
       {
        "t": "text",
        "v": ". A card opens in the margin. Type the comment."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "On a card you can reply, resolve the comment when it is settled, or delete it. "
      },
      {
       "t": "bold",
       "v": "Show comments"
      },
      {
       "t": "text",
       "v": " hides the cards and brings them back. The PDF never has comments in it. The Word copy does, as Word's own."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Track changes"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "Track changes"
      },
      {
       "t": "text",
       "v": ", or press "
      },
      {
       "t": "code",
       "v": "Ctrl+Shift+E"
      },
      {
       "t": "text",
       "v": ". From then on DocuGrid marks what you change instead of just changing it:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "New words"
       },
       {
        "t": "text",
        "v": " are underlined."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Deleted words"
       },
       {
        "t": "text",
        "v": " stay where they were, struck through."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Words that look different"
       },
       {
        "t": "text",
        "v": ", such as new bold text, have dots under them."
       }
      ],
      [
       {
        "t": "bold",
        "v": "New and joined paragraphs"
       },
       {
        "t": "text",
        "v": " have a ¶ sign at their end."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Tables, charts, pictures and equations"
       },
       {
        "t": "text",
        "v": " that were put in or deleted have a frame."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Each person has a colour, and a bar in the margin shows every paragraph with a change. Point at the bar to see who changed what, and when. "
      },
      {
       "t": "bold",
       "v": "Your name"
      },
      {
       "t": "text",
       "v": ", above the comments in the margin, sets the name that others see."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "New numbers from your data are not marked, because nobody typed them."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "Some things are not tracked: moving a block, turning a paragraph into a list, captions, the text of notes, and the settings of tables, charts and pictures. They change at once."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Go through the changes"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "Review pane"
      },
      {
       "t": "text",
       "v": ". It lists every change and open comment in the order of the report."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click a card, or use "
       },
       {
        "t": "bold",
        "v": "Next"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Previous"
       },
       {
        "t": "text",
        "v": ", to see a change on the page."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Accept"
       },
       {
        "t": "text",
        "v": " to make the change, or "
       },
       {
        "t": "bold",
        "v": "Reject"
       },
       {
        "t": "text",
        "v": " to have it as it was before."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Accept all"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Reject all"
       },
       {
        "t": "text",
        "v": " do it for the whole report. "
       },
       {
        "t": "code",
        "v": "Ctrl+Z"
       },
       {
        "t": "text",
        "v": " brings everything back."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Final text"
      },
      {
       "t": "text",
       "v": " shows the pages without any marks, to read only. Click "
      },
      {
       "t": "bold",
       "v": "Show the changes"
      },
      {
       "t": "text",
       "v": " to go back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Send it to others"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "While changes wait, the "
      },
      {
       "t": "bold",
       "v": "Publish"
      },
      {
       "t": "text",
       "v": " panel has a "
      },
      {
       "t": "bold",
       "v": "Tracked changes"
      },
      {
       "t": "text",
       "v": " box:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Show them in the PDF:"
       },
       {
        "t": "text",
        "v": " the PDF has the colours, bars and signs, and says at the foot of each page whose colour is whose. Leave it unticked for the final text, as if you had accepted every change."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Keep them in the Word copy:"
       },
       {
        "t": "text",
        "v": " the changes are Word's own tracked changes, so others can accept or reject them in Word. Untick it for the final text."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "Tracked changes show what you deleted. Before you send a report outside, untick both boxes, or accept or reject the changes first."
      }
     ]
    }
   ]
  },
  "fonts-languages": {
   "title": "Fonts, Bangla and Arabic",
   "blocks": [
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The document font"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "document font"
      },
      {
       "t": "text",
       "v": " is used for all the text in the report, unless you pick another font for some words."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Open the "
       },
       {
        "t": "bold",
        "v": "Layout"
       },
       {
        "t": "text",
        "v": " tab of the ribbon."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick a font in the "
       },
       {
        "t": "bold",
        "v": "Document font"
       },
       {
        "t": "text",
        "v": " box."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The list has three groups:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Bundled with DocuGrid:"
       },
       {
        "t": "text",
        "v": " fonts that come with the app. Every PC can show them."
       }
      ],
      [
       {
        "t": "bold",
        "v": "On this PC:"
       },
       {
        "t": "text",
        "v": " fonts installed on your computer."
       }
      ],
      [
       {
        "t": "bold",
        "v": "In this document:"
       },
       {
        "t": "text",
        "v": " fonts saved inside this report, so it looks the same on every PC."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "What the file keeps of a font"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "When you use a font from your PC, DocuGrid saves a copy of it inside the report when you save. Someone who opens the report on another PC sees the same letters."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To keep the file small, the copy holds only:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "the font styles that the report uses, such as regular and bold,"
       }
      ],
      [
       {
        "t": "text",
        "v": "the letters that the report uses, with all English letters, digits and common signs."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The text of the report is never changed by this. If your font's licence does not allow a copy in the file, only the PDF has it."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Typing a new letter."
      },
      {
       "t": "text",
       "v": " On a PC that has the font, just type: the letter goes into the copy when you save. On a PC without the font, a letter that the copy does not have is shown in "
      },
      {
       "t": "bold",
       "v": "Noto Sans"
      },
      {
       "t": "text",
       "v": ", and a note names the font and the letter. Nothing is lost. Save the report on a PC that has the font, and the letter is in that font again."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Keep whole fonts"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Choose this when someone without your font will go on writing the report. They can then type any letter in it, and use bold and italic."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Open the "
       },
       {
        "t": "bold",
        "v": "Layout"
       },
       {
        "t": "text",
        "v": " tab and click "
       },
       {
        "t": "bold",
        "v": "Fonts in the file"
       },
       {
        "t": "text",
        "v": ". The window lists the fonts of your PC that the report uses, and how the file holds each."
       }
      ],
      [
       {
        "t": "text",
        "v": "Tick "
       },
       {
        "t": "bold",
        "v": "Keep whole fonts in this report"
       },
       {
        "t": "text",
        "v": " and click "
       },
       {
        "t": "bold",
        "v": "Apply"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Save the report."
       }
      ]
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Do this on a PC that has the font. A PC without it cannot make a copy whole again, and the window says so. The choice is remembered, and it is done when the report is saved on a PC that has the font."
       }
      ],
      [
       {
        "t": "text",
        "v": "The file gets much larger, often by 1 MB or more for a font. If the fonts together would take more than 60 MB, only the letters used are kept, and the window says so."
       }
      ],
      [
       {
        "t": "text",
        "v": "To make the file small again, take the tick away and save on a PC that has the font."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "An older DocuGrid cannot open a report that was saved with a font from your PC by this version. To send it to someone with an older one, set the fonts to Noto and save a copy, or send the PDF."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "A different font or size for some words"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Select the words."
       }
      ],
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab, pick a font in the "
       },
       {
        "t": "bold",
        "v": "Font"
       },
       {
        "t": "text",
        "v": " box, or a size in the "
       },
       {
        "t": "bold",
        "v": "Size"
       },
       {
        "t": "text",
        "v": " box."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Writing in Bangla or Arabic"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Type with your Windows keyboard for that language, as you would anywhere else. DocuGrid joins the letters correctly in the editor and in the PDF."
      }
     ]
    },
    {
     "t": "img",
     "alt": "A report with an English paragraph, a Bangla paragraph and an Arabic paragraph written right to left",
     "src": "img/languages.jpg"
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "If the document font does not have Bangla or Arabic letters, DocuGrid uses the Noto font for those letters, so they never turn into empty boxes."
       }
      ],
      [
       {
        "t": "text",
        "v": "Arabic letters run from right to left by themselves, but the paragraph still starts at the left edge. To start an Arabic paragraph at the right edge, click in it and click the "
       },
       {
        "t": "bold",
        "v": "⇄"
       },
       {
        "t": "text",
        "v": " button on the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab until DocuGrid says "
       },
       {
        "t": "bold",
        "v": "RTL"
       },
       {
        "t": "text",
        "v": ". Each click moves to the next choice: "
       },
       {
        "t": "bold",
        "v": "automatic"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "LTR"
       },
       {
        "t": "text",
        "v": " (left to right) or "
       },
       {
        "t": "bold",
        "v": "RTL"
       },
       {
        "t": "text",
        "v": " (right to left)."
       }
      ],
      [
       {
        "t": "text",
        "v": "The "
       },
       {
        "t": "bold",
        "v": "Lang"
       },
       {
        "t": "text",
        "v": " box on the "
       },
       {
        "t": "bold",
        "v": "Home"
       },
       {
        "t": "text",
        "v": " tab tells DocuGrid which language a paragraph is in. Leave it on "
       },
       {
        "t": "bold",
        "v": "Lang auto"
       },
       {
        "t": "text",
        "v": " for most text. Setting it marks the paragraph's language in the PDF, which helps screen readers read it aloud correctly."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "When you copy Bangla text out of a PDF, some PDF readers add a space inside a word. The PDF itself is correct; the extra space comes from the reader."
      }
     ]
    }
   ]
  },
  "outline-sections": {
   "title": "Organise with the outline and sections",
   "blocks": [
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The outline"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Outline"
      },
      {
       "t": "text",
       "v": " on the left of the page lists everything in your report, in order. Headings are shown with "
      },
      {
       "t": "bold",
       "v": "H1"
      },
      {
       "t": "text",
       "v": " to "
      },
      {
       "t": "bold",
       "v": "H6"
      },
      {
       "t": "text",
       "v": ", and the text under a heading is indented below it. To show or hide the outline, click "
      },
      {
       "t": "bold",
       "v": "Outline"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Layout"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "bold",
       "v": "View"
      },
      {
       "t": "text",
       "v": " tab of the ribbon."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The outline panel beside the page, listing the report's sections and blocks",
     "src": "img/outline.jpg"
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Jump to a part:"
       },
       {
        "t": "text",
        "v": " click its line in the outline."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Fold a heading:"
       },
       {
        "t": "text",
        "v": " click the small arrow before it to hide what is under it. "
       },
       {
        "t": "bold",
        "v": "Fold all"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Show all"
       },
       {
        "t": "text",
        "v": " at the top do this for the whole report."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Move a block:"
       },
       {
        "t": "text",
        "v": " hold the mouse over its line and click "
       },
       {
        "t": "bold",
        "v": "↑"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "↓"
       },
       {
        "t": "text",
        "v": ". A heading takes all the text under it along. You can also drag a line onto another line, or press "
       },
       {
        "t": "code",
        "v": "Alt+Shift+Up"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "code",
        "v": "Alt+Shift+Down"
       },
       {
        "t": "text",
        "v": " in the page."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Copy a block:"
       },
       {
        "t": "text",
        "v": " click "
       },
       {
        "t": "bold",
        "v": "⧉"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Delete a block:"
       },
       {
        "t": "text",
        "v": " click "
       },
       {
        "t": "bold",
        "v": "✕"
       },
       {
        "t": "text",
        "v": ", or select its line and press "
       },
       {
        "t": "code",
        "v": "Delete"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Every change in the outline is an ordinary edit, so "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " puts it back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Sections and master pages"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A "
      },
      {
       "t": "bold",
       "v": "section"
      },
      {
       "t": "text",
       "v": " is a run of pages with the same look. A typical report has three: a cover, a short front part (summary, contents), and the main body."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Each section uses a "
      },
      {
       "t": "bold",
       "v": "master page"
      },
      {
       "t": "text",
       "v": ", which sets the paper size, the margins, and the header and footer. DocuGrid comes with four:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Cover:"
       },
       {
        "t": "text",
        "v": " no header or footer."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Front Matter:"
       },
       {
        "t": "text",
        "v": " a footer with the page number."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Report Body:"
       },
       {
        "t": "text",
        "v": " a header, and a footer with the page number."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Wide Landscape:"
       },
       {
        "t": "text",
        "v": " pages turned on their side, for wide tables."
       }
      ]
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Add a section"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click anywhere in the section that the new one should follow."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "+ New section after this one"
       },
       {
        "t": "text",
        "v": " under the outline, or "
       },
       {
        "t": "bold",
        "v": "Section"
       },
       {
        "t": "text",
        "v": " on the "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab."
       }
      ],
      [
       {
        "t": "text",
        "v": "The new section starts on a new page, with the "
       },
       {
        "t": "bold",
        "v": "Report Body"
       },
       {
        "t": "text",
        "v": " master page. The cursor is in it, ready to type."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "For a cover or a page that you design yourself, see "
      },
      {
       "t": "link",
       "v": "Draw a cover or a free-layout page",
       "to": "free-layout"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Name a section and pick its master page"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click anywhere in the section."
       }
      ],
      [
       {
        "t": "text",
        "v": "Under the outline, in "
       },
       {
        "t": "bold",
        "v": "This section"
       },
       {
        "t": "text",
        "v": ", type a "
       },
       {
        "t": "bold",
        "v": "Section name"
       },
       {
        "t": "text",
        "v": ". It is shown in the outline."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick a "
       },
       {
        "t": "bold",
        "v": "Master Page"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To change the paper, the margins or the design of a master page, see "
      },
      {
       "t": "link",
       "v": "Set up and design the page",
       "to": "page-setup"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Change a header or footer"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Header and footer"
       },
       {
        "t": "text",
        "v": " and choose "
       },
       {
        "t": "bold",
        "v": "Header of this page"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Footer of this page"
       },
       {
        "t": "text",
        "v": ". You can also double-click the top or bottom margin of a page."
       }
      ],
      [
       {
        "t": "text",
        "v": "A box opens with three parts: "
       },
       {
        "t": "bold",
        "v": "Start"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Centre"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "End"
       },
       {
        "t": "text",
        "v": " (left, middle and right on a left-to-right page). Type the text you want in each."
       }
      ],
      [
       {
        "t": "text",
        "v": "To add the page number, the number of pages, the report title or the section's name, click a button after "
       },
       {
        "t": "bold",
        "v": "Insert:"
       },
       {
        "t": "text",
        "v": ". "
       },
       {
        "t": "bold",
        "v": "Picture…"
       },
       {
        "t": "text",
        "v": " adds a logo and "
       },
       {
        "t": "bold",
        "v": "Date…"
       },
       {
        "t": "text",
        "v": " today's date. It shows as "
       },
       {
        "t": "code",
        "v": "{page}"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "{pages}"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "{title}"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "{section}"
       },
       {
        "t": "text",
        "v": "; the PDF prints the real value there. For example, "
       },
       {
        "t": "code",
        "v": "Page {page} of {pages}"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Done"
       },
       {
        "t": "text",
        "v": " or press "
       },
       {
        "t": "bold",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": ". "
       },
       {
        "t": "bold",
        "v": "Escape"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Cancel"
       },
       {
        "t": "text",
        "v": " leaves it as it was."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The header and footer belong to the master page, so every section on that master page changes. Press "
      },
      {
       "t": "bold",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " straight after to take the change back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Page columns"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A section can flow its text in up to four columns, like a newsletter."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click in the section."
       }
      ],
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Layout"
       },
       {
        "t": "text",
        "v": " tab, click "
       },
       {
        "t": "bold",
        "v": "Columns"
       },
       {
        "t": "text",
        "v": " and pick how many, and the gap between them."
       }
      ],
      [
       {
        "t": "text",
        "v": "To make one block, such as a heading or a wide table, run across all the columns, click in it and click "
       },
       {
        "t": "bold",
        "v": "Span columns"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "To start the next column early, press "
       },
       {
        "t": "code",
        "v": "Ctrl+Shift+Enter"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "On the last page of a run of columns, the text is shared out so the columns end at about the same height, and a heading after the columns stays on that page. Arabic text fills its columns from the right, and is shared out the same way."
      }
     ]
    }
   ]
  },
  "page-setup": {
   "title": "Set up and design the page",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Layout"
      },
      {
       "t": "text",
       "v": " tab sets how the pages look. What you set belongs to the "
      },
      {
       "t": "bold",
       "v": "master page"
      },
      {
       "t": "text",
       "v": " of the section you are in, so every section with that master page changes. "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " takes each change back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Paper, margins and page numbers"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click in the text and click "
       },
       {
        "t": "bold",
        "v": "Layout"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Page setup"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Set the paper, the orientation and the margins. "
       },
       {
        "t": "bold",
        "v": "Custom size"
       },
       {
        "t": "text",
        "v": " takes a width and a height of your own."
       }
      ],
      [
       {
        "t": "text",
        "v": "If the report will be bound, set a "
       },
       {
        "t": "bold",
        "v": "binding margin"
       },
       {
        "t": "text",
        "v": " and the side it is bound on. The room is added to that side."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick how page numbers are written, such as 1, i or ১, and whether they start again in each section."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Apply"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To change the pages of this section only, choose "
      },
      {
       "t": "bold",
       "v": "A new master page, for this section only"
      },
      {
       "t": "text",
       "v": " and give it a name."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Drag the margins on the rulers"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The page with the cursor has a ruler over it and one at its left. The shaded ends are the margins."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Point at the edge between the shaded and the white part of a ruler. The pointer turns into a double arrow."
       }
      ],
      [
       {
        "t": "text",
        "v": "Drag it. A line shows where the text will start, with the size of the margin. "
       },
       {
        "t": "code",
        "v": "Esc"
       },
       {
        "t": "text",
        "v": " leaves it as it was."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "As in "
      },
      {
       "t": "bold",
       "v": "Page setup"
      },
      {
       "t": "text",
       "v": ", every section on the same master page changes. "
      },
      {
       "t": "bold",
       "v": "View"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Ruler"
      },
      {
       "t": "text",
       "v": " hides both rulers."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To measure in millimetres, centimetres or inches, pick one in the units list on the "
      },
      {
       "t": "bold",
       "v": "View"
      },
      {
       "t": "text",
       "v": " tab. The rulers and the "
      },
      {
       "t": "bold",
       "v": "Page setup"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "Paragraph"
      },
      {
       "t": "text",
       "v": " windows then use it. Your report does not change."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Different first, odd and even pages"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In "
      },
      {
       "t": "bold",
       "v": "Page setup"
      },
      {
       "t": "text",
       "v": " you can also tick:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Different on the first page of each section:"
       },
       {
        "t": "text",
        "v": " the first page gets a header and footer of its own, empty at first."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Different on even pages:"
       },
       {
        "t": "text",
        "v": " for reports printed on both sides."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Mirror the margins of facing pages:"
       },
       {
        "t": "text",
        "v": " left and right become inside and outside."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Then double-click the top or bottom margin of a page to fill in its header or footer. The box says which pages it is for. "
      },
      {
       "t": "bold",
       "v": "Picture…"
      },
      {
       "t": "text",
       "v": " adds a logo, and "
      },
      {
       "t": "bold",
       "v": "Date…"
      },
      {
       "t": "text",
       "v": " a date that is always today's."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Watermark, colour and border"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "Layout"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Page design"
      },
      {
       "t": "text",
       "v": ". You can put words such as CONFIDENTIAL or a logo behind the text, colour the page, lay a photo over it, add a coloured band at one side, and draw a border. Tick "
      },
      {
       "t": "bold",
       "v": "On every master page of the report"
      },
      {
       "t": "text",
       "v": " to use the design on all pages, the cover too."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Line numbers"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In "
      },
      {
       "t": "bold",
       "v": "Page setup"
      },
      {
       "t": "text",
       "v": ", set "
      },
      {
       "t": "bold",
       "v": "Line numbers"
      },
      {
       "t": "text",
       "v": " to "
      },
      {
       "t": "bold",
       "v": "Each page"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Each section"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "bold",
       "v": "Run on through the report"
      },
      {
       "t": "text",
       "v": ". "
      },
      {
       "t": "bold",
       "v": "Show every"
      },
      {
       "t": "text",
       "v": " 5 numbers only every fifth line. A paragraph can be left out: tick "
      },
      {
       "t": "bold",
       "v": "No line numbers"
      },
      {
       "t": "text",
       "v": " in its "
      },
      {
       "t": "bold",
       "v": "Paragraph window"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Hyphenation"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Layout"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Hyphenation"
      },
      {
       "t": "text",
       "v": " lets long words break at the end of a line. It works for English and other languages with hyphens, not for Bangla."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "For a print shop"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In "
      },
      {
       "t": "bold",
       "v": "Publish"
      },
      {
       "t": "text",
       "v": ", pick the "
      },
      {
       "t": "bold",
       "v": "Print shop"
      },
      {
       "t": "text",
       "v": " preset. The PDF then has crop marks, and colours run 3 mm past the cut. Its colours are RGB; most print shops convert them, but ask yours."
      }
     ]
    }
   ]
  },
  "inserting": {
   "title": "Add pictures, equations and page breaks",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " tab of the ribbon adds things to the report. Each one goes in after the block the cursor is in."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The Insert tab of the ribbon",
     "src": "img/insert-ribbon.jpg"
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "The + button on an empty line."
      },
      {
       "t": "text",
       "v": " Click into an empty line and a small "
      },
      {
       "t": "bold",
       "v": "+"
      },
      {
       "t": "text",
       "v": " appears beside it. Click it for a short menu of the things you add most: headings, lists, tables, charts, equations, pictures and page breaks."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "A picture or logo"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click where the picture should go."
       }
      ],
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab, click "
       },
       {
        "t": "bold",
        "v": "Image"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick a PNG, JPEG or SVG file and click "
       },
       {
        "t": "bold",
        "v": "Open"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click the picture and open the "
       },
       {
        "t": "bold",
        "v": "Picture"
       },
       {
        "t": "text",
        "v": " tab. Click "
       },
       {
        "t": "bold",
        "v": "Alt text"
       },
       {
        "t": "text",
        "v": " and type a short description, for example "
       },
       {
        "t": "italic",
        "v": "Bank logo"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "italic",
        "v": "Photo of the new branch"
       },
       {
        "t": "text",
        "v": ". Screen readers read it aloud, so people who cannot see the picture know what it shows."
       }
      ],
      [
       {
        "t": "text",
        "v": "If you want words under the picture in the PDF, click "
       },
       {
        "t": "bold",
        "v": "Caption"
       },
       {
        "t": "text",
        "v": " and type them."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A copy of the picture is saved inside the report, so it does not matter if the original file is moved later."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "How DocuGrid keeps pictures small"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A phone photo has far more in it than a page can show. When you add one, DocuGrid makes it smaller, to what fills your report's largest page at 300 dots an inch, which is as sharp as a good printer prints. A message says how large the picture was and is. This is the same for pictures that you insert or paste, and for those of a template. A picture that would not get smaller this way stays as it is."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The place where a photo was taken, the camera's details and comments do not come into the report. A photo that the phone holds on its side is turned upright first, and its colours stay right."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Want everything that the picture has? You may, if you will crop it closely, spread it over a whole page, or move it to a much larger page later."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Layout"
       },
       {
        "t": "text",
        "v": " tab, click "
       },
       {
        "t": "bold",
        "v": "Pictures in the file"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Tick "
       },
       {
        "t": "bold",
        "v": "Keep full pictures in this report"
       },
       {
        "t": "text",
        "v": " and click "
       },
       {
        "t": "bold",
        "v": "Apply"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Add the picture."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The choice counts for pictures that you add from then on. Those already in the report stay as they are, so add one again to have it in full. The report's file gets much larger, so untick it again when you are done."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "A logo that stays sharp at any size"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If you have your logo as an SVG file, insert that. If you have only a PNG or JPEG of it, click "
      },
      {
       "t": "bold",
       "v": "Logo as shapes"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " tab and pick the file: DocuGrid redraws it as shapes. It works for simple logos in a few flat colours. Look closely at the result, since small letters and fine lines can change. A photo is refused."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Make a picture or chart bigger or smaller"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "On the pages, click the picture or chart. A blue frame with small squares (handles) shows round it."
       }
      ],
      [
       {
        "t": "text",
        "v": "Drag a handle. The frame shows the new size and how much of the column it fills. Let go and the pages show the picture at that width, still in the middle of the column."
       }
      ],
      [
       {
        "t": "text",
        "v": "A chart is either half or full width: drag it narrower than three quarters of the column for half width."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "With the picture selected, "
      },
      {
       "t": "code",
       "v": "Delete"
      },
      {
       "t": "text",
       "v": " removes it, the arrow keys move the cursor past it, and "
      },
      {
       "t": "code",
       "v": "Escape"
      },
      {
       "t": "text",
       "v": " lets it go. "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " undoes a change in size or a delete."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To put a picture or a half-width chart at the side, click it and press "
      },
      {
       "t": "bold",
       "v": "Left"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Centre"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "bold",
       "v": "Right"
      },
      {
       "t": "text",
       "v": " above it."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Picture"
      },
      {
       "t": "text",
       "v": " tab has the same choices, and a box for an exact width in percent of the column. "
      },
      {
       "t": "bold",
       "v": "Own size"
      },
      {
       "t": "text",
       "v": " shows the picture at its own size again. For a chart, the "
      },
      {
       "t": "bold",
       "v": "Chart"
      },
      {
       "t": "text",
       "v": " tab has "
      },
      {
       "t": "bold",
       "v": "Full"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Half"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "bold",
       "v": "Landscape"
      },
      {
       "t": "text",
       "v": " width and "
      },
      {
       "t": "bold",
       "v": "Edit chart"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Let the text go around it"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click the picture or chart."
       }
      ],
      [
       {
        "t": "text",
        "v": "On its tab, click "
       },
       {
        "t": "bold",
        "v": "Wrap text"
       },
       {
        "t": "text",
        "v": ". It moves to the right, and the paragraphs after it stand beside it."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Left"
       },
       {
        "t": "text",
        "v": " to have it at the other side. "
       },
       {
        "t": "bold",
        "v": "Centre"
       },
       {
        "t": "text",
        "v": " ends the wrapping."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Below its foot the text is as wide as the page again. A table, an equation or another picture starts below it too. Text needs some room: a picture wider than about three quarters of the column has none beside it. "
      },
      {
       "t": "bold",
       "v": "Wrap text"
      },
      {
       "t": "text",
       "v": " does not work in columns or on a free-layout page."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Crop, turn or frame a picture"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Picture"
      },
      {
       "t": "text",
       "v": " tab has these too:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Crop:"
       },
       {
        "t": "text",
        "v": " drag the handles over the picture; what goes is pale. Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " to crop or "
       },
       {
        "t": "code",
        "v": "Escape"
       },
       {
        "t": "text",
        "v": " to leave it. "
       },
       {
        "t": "bold",
        "v": "Left"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Right"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Top"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Bottom"
       },
       {
        "t": "text",
        "v": " take exact percents. "
       },
       {
        "t": "bold",
        "v": "No crop"
       },
       {
        "t": "text",
        "v": " brings all of it back."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Rotate:"
       },
       {
        "t": "text",
        "v": " turn it by a quarter with the two buttons, or type an "
       },
       {
        "t": "bold",
        "v": "Angle"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Border:"
       },
       {
        "t": "text",
        "v": " type a thickness and pick a "
       },
       {
        "t": "bold",
        "v": "Border colour"
       },
       {
        "t": "text",
        "v": ". 0 takes the border away."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "A crop hides, it does not delete."
      },
      {
       "t": "text",
       "v": " The part you cut away stays in the .dgd file, so anyone you send that file to can bring it back. It is not in the PDF or the Word copy, except for a drawing (SVG): there the hidden part is out of sight but still in the file. If something in a picture must not be seen, cut it out in a picture program before you put it in the report."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "A symbol"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Symbol"
      },
      {
       "t": "text",
       "v": " and click the ones you need, such as ৳ or ©. The panel stays open until you close it, and shows the ones you used last."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Zoom the pages"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Hold "
      },
      {
       "t": "code",
       "v": "Ctrl"
      },
      {
       "t": "text",
       "v": " and turn the mouse wheel, or press "
      },
      {
       "t": "code",
       "v": "Ctrl"
      },
      {
       "t": "text",
       "v": " and the number pad’s "
      },
      {
       "t": "code",
       "v": "+"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "code",
       "v": "-"
      },
      {
       "t": "text",
       "v": ", to zoom the pages in or out (the other "
      },
      {
       "t": "code",
       "v": "+"
      },
      {
       "t": "text",
       "v": " key makes superscript). "
      },
      {
       "t": "code",
       "v": "Ctrl+0"
      },
      {
       "t": "text",
       "v": " goes back to 100%. The zoom box beside "
      },
      {
       "t": "bold",
       "v": "Classic editor"
      },
      {
       "t": "text",
       "v": " shows the zoom; pick a level there, or "
      },
      {
       "t": "bold",
       "v": "Page width"
      },
      {
       "t": "text",
       "v": " to fit the page across the window. The zoom changes only how the pages look on screen, not the PDF."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "An equation"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click where the equation should go."
       }
      ],
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab, click "
       },
       {
        "t": "bold",
        "v": "Equation"
       },
       {
        "t": "text",
        "v": ". A box opens."
       }
      ],
      [
       {
        "t": "text",
        "v": "Press buttons for the parts: "
       },
       {
        "t": "bold",
        "v": "Fraction"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Root"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Power"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Sum"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Brackets"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Matrix"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Greek"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Signs"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Words"
       },
       {
        "t": "text",
        "v": " (upright letters with their spaces, such as "
       },
       {
        "t": "italic",
        "v": "Tier 1 capital"
       },
       {
        "t": "text",
        "v": "). The equation is drawn above the text as it will look in the report, with a small square for each part that is still empty."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type into the black square, then press "
       },
       {
        "t": "code",
        "v": "Tab"
       },
       {
        "t": "text",
        "v": " for the next one. After the last one, "
       },
       {
        "t": "code",
        "v": "Tab"
       },
       {
        "t": "text",
        "v": " goes to the end."
       }
      ],
      [
       {
        "t": "text",
        "v": "When the box says "
       },
       {
        "t": "bold",
        "v": "Looks good."
       },
       {
        "t": "text",
        "v": ", click "
       },
       {
        "t": "bold",
        "v": "Done"
       },
       {
        "t": "text",
        "v": " or press "
       },
       {
        "t": "code",
        "v": "Ctrl+Enter"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To put something you already typed in a fraction, a root or brackets, select it in the text first, then press the button."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If you know LaTeX, type it in the text yourself, for example "
      },
      {
       "t": "code",
       "v": "\\frac{a}{b} \\times 100"
      },
      {
       "t": "text",
       "v": ". The box says what is wrong when it can’t be drawn. For a number from "
      },
      {
       "t": "bold",
       "v": "Tables & Calc"
      },
      {
       "t": "text",
       "v": ", type its name in double brackets, for example "
      },
      {
       "t": "code",
       "v": "{{Loans[Rate]}}"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "For a small equation inside a sentence, type "
      },
      {
       "t": "code",
       "v": "$$"
      },
      {
       "t": "text",
       "v": " in the text, or click "
      },
      {
       "t": "bold",
       "v": "Inline eq."
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " tab."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To change an equation, double-click it on the pages (or click it in the classic editor)."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "A page break"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To start the next block on a new page, press "
      },
      {
       "t": "code",
       "v": "Ctrl+Enter"
      },
      {
       "t": "text",
       "v": " or click "
      },
      {
       "t": "bold",
       "v": "Page break"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " tab."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To draw a cover or a page where you place everything yourself, see "
      },
      {
       "t": "link",
       "v": "Draw a cover or a free-layout page",
       "to": "free-layout"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To start a new part of the report with a different look, such as a landscape page for a wide table, add a section instead. See "
      },
      {
       "t": "link",
       "v": "Organise with the outline and sections",
       "to": "outline-sections"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Tables, charts and live values"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Value"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Table"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "New table"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "Chart"
      },
      {
       "t": "text",
       "v": " buttons bring numbers from "
      },
      {
       "t": "bold",
       "v": "Tables & Calc"
      },
      {
       "t": "text",
       "v": " into the report. When the numbers change, the report changes with them. See "
      },
      {
       "t": "link",
       "v": "Put live numbers in your sentences",
       "to": "live-values"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "link",
       "v": "Make tables and put them in the report",
       "to": "calc-tables"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "link",
       "v": "Make a chart",
       "to": "charts"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "sidebars": {
   "title": "Add a sidebar, pull quote or key figure",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A sidebar is a box beside the text, and the text goes around it. Use one for a side note, a sentence you want people to see, or one important number."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Put one in"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click in the paragraph it should stand beside. A long paragraph works best."
       }
      ],
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab, click "
       },
       {
        "t": "bold",
        "v": "Sidebar"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Pull quote"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Key figure"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type. The box grows with the text. Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " on an empty last line to go on in the text below it."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The three kinds:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Sidebar:"
       },
       {
        "t": "text",
        "v": " a shaded box for a few lines of text or a list."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Pull quote:"
       },
       {
        "t": "text",
        "v": " a sentence in large type, with a line above and below. Select the sentence first to put it in the box; it stays in your text as well."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Key figure:"
       },
       {
        "t": "text",
        "v": " a number in very large type. Type the number, press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": ", and type what it is."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A box holds text only. Pictures, tables and charts go in the report itself."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Change it"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click in the box. The "
      },
      {
       "t": "bold",
       "v": "Sidebar"
      },
      {
       "t": "text",
       "v": " tab opens:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Left"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Right"
       },
       {
        "t": "text",
        "v": " set its side."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Normal"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Quote"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Key figure"
       },
       {
        "t": "text",
        "v": " turn one kind into another."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Width"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Inset"
       },
       {
        "t": "text",
        "v": " set its size and the space inside it."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Fill colour"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Line colour"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Line"
       },
       {
        "t": "text",
        "v": " set its look."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Into the text"
       },
       {
        "t": "text",
        "v": " makes it ordinary paragraphs. "
       },
       {
        "t": "bold",
        "v": "Delete"
       },
       {
        "t": "text",
        "v": " takes it out with its text."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Good to know"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "The box belongs to its place, not to the paragraph. If you move or delete the paragraph above it, the box stands beside the one that is above it then."
       }
      ],
      [
       {
        "t": "text",
        "v": "A box so wide that little text fits beside it stands between the paragraphs. So does one in a section with columns."
       }
      ],
      [
       {
        "t": "text",
        "v": "On a free-layout page, draw a text frame instead. See "
       },
       {
        "t": "link",
        "v": "Draw a cover or a free-layout page",
        "to": "free-layout"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "A screen reader reads the box after the paragraph it stands beside."
       }
      ]
     ]
    }
   ]
  },
  "free-layout": {
   "title": "Draw a cover or a free-layout page",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "On an ordinary page the text runs down from the top. On a "
      },
      {
       "t": "bold",
       "v": "free-layout page"
      },
      {
       "t": "text",
       "v": " you put each thing where you want it, in a box called a "
      },
      {
       "t": "bold",
       "v": "frame"
      },
      {
       "t": "text",
       "v": ". Use one for a cover, a back cover or a brochure."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The quickest way is to start from a ready-made one: "
      },
      {
       "t": "bold",
       "v": "From template"
      },
      {
       "t": "text",
       "v": " has two reports with a cover and two flyers. See "
      },
      {
       "t": "link",
       "v": "Start from a template",
       "to": "templates"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Add a free-layout page"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click in the report beside the place for the page."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Free-layout page"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick "
       },
       {
        "t": "bold",
        "v": "Before this section"
       },
       {
        "t": "text",
        "v": " for a cover, or "
       },
       {
        "t": "bold",
        "v": "After this section"
       },
       {
        "t": "text",
        "v": " for a back cover."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "An empty page comes in. The "
      },
      {
       "t": "bold",
       "v": "Frame"
      },
      {
       "t": "text",
       "v": " tab opens, with the "
      },
      {
       "t": "bold",
       "v": "Frames"
      },
      {
       "t": "text",
       "v": " lists at the right."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Draw frames"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Frame"
       },
       {
        "t": "text",
        "v": " tab, click "
       },
       {
        "t": "bold",
        "v": "Text"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Picture"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Chart"
       },
       {
        "t": "text",
        "v": ", or a shape: "
       },
       {
        "t": "bold",
        "v": "Rectangle"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Rounded rectangle"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Ellipse"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Line"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Drag on the page. The size shows as you drag. One click makes a frame of a usual size."
       }
      ],
      [
       {
        "t": "text",
        "v": "In a text frame, type. In a picture frame, pick the file."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Table"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Equation"
      },
      {
       "t": "text",
       "v": " make a frame too."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Hold "
       },
       {
        "t": "code",
        "v": "Shift"
       },
       {
        "t": "text",
        "v": " while you draw to get a square, a circle or a level line."
       }
      ],
      [
       {
        "t": "text",
        "v": "Frames jump to the page's edges and middle, the margins and the other frames. Hold "
       },
       {
        "t": "code",
        "v": "Alt"
       },
       {
        "t": "text",
        "v": " to place one freely."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Move and resize a frame"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Move:"
       },
       {
        "t": "text",
        "v": " drag its border. With the frame selected, the arrow keys move it 1 mm, with "
       },
       {
        "t": "code",
        "v": "Shift"
       },
       {
        "t": "text",
        "v": " 5 mm."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Resize:"
       },
       {
        "t": "text",
        "v": " drag one of its eight handles. "
       },
       {
        "t": "bold",
        "v": "Left"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Top"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Width"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Height"
       },
       {
        "t": "text",
        "v": " on the tab take exact numbers."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Select the frame, not its text:"
       },
       {
        "t": "text",
        "v": " press "
       },
       {
        "t": "code",
        "v": "Escape"
       },
       {
        "t": "text",
        "v": ". "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " goes back into the text, "
       },
       {
        "t": "code",
        "v": "Tab"
       },
       {
        "t": "text",
        "v": " goes to the next frame and "
       },
       {
        "t": "code",
        "v": "Delete"
       },
       {
        "t": "text",
        "v": " takes the frame out."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Keep it in place:"
       },
       {
        "t": "text",
        "v": " click "
       },
       {
        "t": "bold",
        "v": "Lock"
       },
       {
        "t": "text",
        "v": ". You can still type in it."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "Text that does not fit is cut off,"
      },
      {
       "t": "text",
       "v": " also in the PDF. The "
      },
      {
       "t": "bold",
       "v": "Frames"
      },
      {
       "t": "text",
       "v": " list says so. Click "
      },
      {
       "t": "bold",
       "v": "Fit height"
      },
      {
       "t": "text",
       "v": " to make the frame as tall as its text, or link it to another frame."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Let text run on in another frame"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Link two text frames, and what does not fit in the first one goes on in the second, as in the columns of a newspaper. The text moves along when you type."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click in the frame with the text and click "
       },
       {
        "t": "bold",
        "v": "Link"
       },
       {
        "t": "text",
        "v": " on the "
       },
       {
        "t": "bold",
        "v": "Frame"
       },
       {
        "t": "text",
        "v": " tab."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click the text frame where the text goes on. Or drag to draw a new one, also on a later page."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "While you work in one of them, "
      },
      {
       "t": "bold",
       "v": "1 of 2"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "2 of 2"
      },
      {
       "t": "text",
       "v": " show on the pages, with a dashed line from one to the other. The arrow keys take you from frame to frame."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Link as many frames as you like, each time from the last one. The text can only go on in the same free-layout pages, on the same page or a later one."
       }
      ],
      [
       {
        "t": "text",
        "v": "Linked frames are equally wide. If you change the width or the inset of one, the others follow."
       }
      ],
      [
       {
        "t": "text",
        "v": "If the frame you link to has text of its own, that text comes after the text that runs in."
       }
      ],
      [
       {
        "t": "text",
        "v": "If you delete one of the frames, its text goes on in the next one. Only with the last frame does the text go too."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Unlink"
       },
       {
        "t": "text",
        "v": " ends the text at the frame you are in. All the text stays in the frames up to there, and the next one is empty."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Colours, lines and layers"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Set the "
      },
      {
       "t": "bold",
       "v": "Fill colour"
      },
      {
       "t": "text",
       "v": ", the "
      },
      {
       "t": "bold",
       "v": "Line colour"
      },
      {
       "t": "text",
       "v": ", the thickness of the "
      },
      {
       "t": "bold",
       "v": "Line"
      },
      {
       "t": "text",
       "v": ", and the "
      },
      {
       "t": "bold",
       "v": "Inset"
      },
      {
       "t": "text",
       "v": ", the space inside the frame, on the "
      },
      {
       "t": "bold",
       "v": "Frame"
      },
      {
       "t": "text",
       "v": " tab."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To put a coloured shape behind your text, select the shape and click "
      },
      {
       "t": "bold",
       "v": "To back"
      },
      {
       "t": "text",
       "v": ". "
      },
      {
       "t": "bold",
       "v": "Forward"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "Backward"
      },
      {
       "t": "text",
       "v": " go one step at a time."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The reading order"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Reading order"
      },
      {
       "t": "text",
       "v": " list says in which order a screen reader reads the page aloud, and in which order the frames follow each other in the Word copy. Linked frames are one item in it. Use its arrows to change it. Shapes are not read."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A ⚠ beside two frames means that they lie over each other, and the one on top is read first. A PDF draws what is read first underneath, so move one of them, or change the order."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "More pages, and what is different"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Add page"
      },
      {
       "t": "text",
       "v": " adds another free-layout page after this one. "
      },
      {
       "t": "bold",
       "v": "Delete page"
      },
      {
       "t": "text",
       "v": " takes the page out with all that is on it."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "A free-layout page has no header, footer or columns, and no page breaks."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "In the Word copy"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Each frame is in the same place in Word as in the PDF, and you can type in it there. Linked frames are linked in Word too. Some things differ:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Lines can break at other words, so linked text may go on at another place. Look at the pages in Word before you send them, or send the PDF."
       }
      ],
      [
       {
        "t": "text",
        "v": "A frame without a colour or an outline grows with its text. One with a colour is made higher when its text is likely too long for it, and the export says so."
       }
      ],
      [
       {
        "t": "text",
        "v": "A footnote in a frame stands in brackets in the text, and a large first letter is an ordinary letter. Word can't have them there. The export names both."
       }
      ],
      [
       {
        "t": "text",
        "v": "A wide table stays in its frame."
       }
      ]
     ]
    }
   ]
  },
  "references": {
   "title": "Cite sources and make an index",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "References"
      },
      {
       "t": "text",
       "v": " tab of the ribbon adds footnotes, contents lists, citations, a list of the works you cite, and an index with page numbers. DocuGrid keeps them right when the report changes."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Footnotes and endnotes"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Put the cursor after a word and click "
      },
      {
       "t": "bold",
       "v": "Footnote"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "bold",
       "v": "Endnote"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "References"
      },
      {
       "t": "text",
       "v": " tab. A footnote stands at the foot of its page, an endnote at the end of the report or of its section. Double-click a note's number to change its text or where it is printed. Delete the number and the note goes too."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Refer to a table, figure or heading"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "References"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Cross-reference"
      },
      {
       "t": "text",
       "v": " and pick what to refer to. The text says, for example, "
      },
      {
       "t": "italic",
       "v": "Table 2"
      },
      {
       "t": "text",
       "v": ", and changes by itself when the numbers do."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Add a contents list"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "References"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Contents list"
      },
      {
       "t": "text",
       "v": " for a list of the headings, tables or figures with their page numbers, anywhere in the report. Left alone, a list of headings has Heading 1 to 3; pick how far it goes under "
      },
      {
       "t": "bold",
       "v": "Headings listed"
      },
      {
       "t": "text",
       "v": ". To take it out, put the cursor at the start of the paragraph after it and press "
      },
      {
       "t": "code",
       "v": "Backspace"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Cite a work"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click where the citation should go and click "
       },
       {
        "t": "bold",
        "v": "Citation"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "The first time, DocuGrid asks for the source: its author, title and year. Write people as "
       },
       {
        "t": "italic",
        "v": "Rahman, Azam"
       },
       {
        "t": "text",
        "v": ", and organisations as they are."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type the pages if you want them, such as "
       },
       {
        "t": "code",
        "v": "12"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "12-14"
       },
       {
        "t": "text",
        "v": ", and click "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The text shows, for example, "
      },
      {
       "t": "italic",
       "v": "(Bangladesh Bank, 2023, p. 12)"
      },
      {
       "t": "text",
       "v": ". Double-click a citation on the pages to change it."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Sources"
      },
      {
       "t": "text",
       "v": " lists every work, to add, change or delete one, and sets the style: author and year, or numbers such as "
      },
      {
       "t": "italic",
       "v": "[1]"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Add the reference list"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click at the end of the report and click "
      },
      {
       "t": "bold",
       "v": "Reference list"
      },
      {
       "t": "text",
       "v": ". It lists the works you cite, in order, and follows every change."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make an index"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Select a word or a few words that readers may look for, and click "
       },
       {
        "t": "bold",
        "v": "Mark for index"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Listed as"
       },
       {
        "t": "text",
        "v": " is what the index will say. To group terms, fill in the second box too: "
       },
       {
        "t": "italic",
        "v": "LCR"
       },
       {
        "t": "text",
        "v": " under "
       },
       {
        "t": "italic",
        "v": "Ratios"
       },
       {
        "t": "text",
        "v": ", for example."
       }
      ],
      [
       {
        "t": "text",
        "v": "Tick the box at the bottom to mark the words wherever the report uses them, and click "
       },
       {
        "t": "bold",
        "v": "Mark"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click at the end of the report and click "
       },
       {
        "t": "bold",
        "v": "Index"
       },
       {
        "t": "text",
        "v": ". It lists the terms in order of the alphabet with their page numbers."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The marked words look the same as before. To change a term or take it out, click in the marked words and click "
      },
      {
       "t": "bold",
       "v": "Mark for index"
      },
      {
       "t": "text",
       "v": " again."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "For an index in two or three columns, put it in a section of its own and set "
      },
      {
       "t": "bold",
       "v": "Columns"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Layout"
      },
      {
       "t": "text",
       "v": " tab. See "
      },
      {
       "t": "link",
       "v": "Organise with the outline and sections",
       "to": "outline-sections"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In a Word copy, right-click the index and choose "
      },
      {
       "t": "bold",
       "v": "Update Field"
      },
      {
       "t": "text",
       "v": ": Word then fills in its own page numbers."
      }
     ]
    }
   ]
  },
  "page-preview": {
   "title": "See the real pages",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The page you type on shows each section as sheets of paper, with page breaks where the PDF will break. To see exactly what the PDF will look like, open the preview."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Open the preview"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Press "
      },
      {
       "t": "code",
       "v": "Ctrl+P"
      },
      {
       "t": "text",
       "v": ", or click "
      },
      {
       "t": "bold",
       "v": "Page preview"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "View"
      },
      {
       "t": "text",
       "v": " tab of the ribbon. The real pages appear on the right of the page you type on."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The page on the left and the real pages of the PDF on the right",
     "src": "img/preview.jpg"
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "The preview updates by itself a moment after you stop typing."
       }
      ],
      [
       {
        "t": "text",
        "v": "The time at the top shows how long the last update took."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "✕"
       },
       {
        "t": "text",
        "v": " at the top of the preview to close it."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "The pages in the editor are a close guide. Lines may break in slightly different places from the PDF. The preview is always exact."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Look over many pages"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Thumbnails"
       },
       {
        "t": "text",
        "v": " on the "
       },
       {
        "t": "bold",
        "v": "View"
       },
       {
        "t": "text",
        "v": " tab shows a small picture of every page. Click one to go there."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Two pages"
       },
       {
        "t": "text",
        "v": " shows the pages side by side."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Zoom"
       },
       {
        "t": "text",
        "v": " sets the size of the pages on screen."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Why use it"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Check where pages break before you print."
       }
      ],
      [
       {
        "t": "text",
        "v": "See headers, footers and page numbers from the master page."
       }
      ],
      [
       {
        "t": "text",
        "v": "Check that Bangla and Arabic letters join and run in the right direction."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Publish"
      },
      {
       "t": "text",
       "v": " panel shows the same pages, and that is where you make the PDF. See "
      },
      {
       "t": "link",
       "v": "Export or print a report",
       "to": "export-pdf"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "templates": {
   "title": "Start from a template",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A template is a ready-made start for a letter, a memo or a report: the page design, the logo, the headings and the places to fill in. DocuGrid comes with eight, in the "
      },
      {
       "t": "bold",
       "v": "templates"
      },
      {
       "t": "text",
       "v": " folder next to the program:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Letterhead:"
       },
       {
        "t": "text",
        "v": " a blank page with your logo and address line."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Formal letter:"
       },
       {
        "t": "text",
        "v": " date, recipient, subject and a signature block."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Internal memo:"
       },
       {
        "t": "text",
        "v": " to, from, date and subject, then the message and the actions."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Quarterly report:"
       },
       {
        "t": "text",
        "v": " a cover page, a contents page and numbered sections, with sample figures, a chart and live values."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Report with a bold cover:"
       },
       {
        "t": "text",
        "v": " a cover on a dark colour, a contents page and numbered sections."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Report with a picture cover:"
       },
       {
        "t": "text",
        "v": " the same with a picture across the top of the cover and the main points beside the title."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Flyer for an event:"
       },
       {
        "t": "text",
        "v": " one page with the date, the place, the programme and how to sign up."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Flyer for a product or service:"
       },
       {
        "t": "text",
        "v": " one page with a headline, a picture, three benefits and how it works."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make a report from a template"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "From template"
       },
       {
        "t": "text",
        "v": " at the top. The templates show with a small picture of their first page."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click the one you want. For one kept somewhere else, click "
       },
       {
        "t": "bold",
        "v": "Open a template file…"
       },
       {
        "t": "text",
        "v": " and pick its "
       },
       {
        "t": "code",
        "v": ".json"
       },
       {
        "t": "text",
        "v": " file."
       }
      ],
      [
       {
        "t": "text",
        "v": "Fill in the fields. Those marked "
       },
       {
        "t": "italic",
        "v": " are needed. Any you leave empty show their name in square brackets, such as "
       },
       {
        "t": "italic",
        "v": "[Copy to]"
       },
       {
        "t": "text",
        "v": "*, so you can fill them in later."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Make document"
       },
       {
        "t": "text",
        "v": ". The new report opens, not yet saved. Click "
       },
       {
        "t": "bold",
        "v": "Save As"
       },
       {
        "t": "text",
        "v": " to keep it."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Change the logo and the company name in the examples to your own before you use them: open the template's folder, put your logo file there with the same name, and change the text in the "
      },
      {
       "t": "code",
       "v": ".json"
      },
      {
       "t": "text",
       "v": " file with Notepad."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Change a cover or a flyer"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The covers and flyers are free-layout pages: each thing stands in a frame of its own that you can move, resize and recolour. See "
      },
      {
       "t": "link",
       "v": "Draw a cover or a free-layout page",
       "to": "free-layout"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Your own picture:"
       },
       {
        "t": "text",
        "v": " click the drawing's border and press "
       },
       {
        "t": "code",
        "v": "Delete"
       },
       {
        "t": "text",
        "v": ". Then click "
       },
       {
        "t": "bold",
        "v": "Picture"
       },
       {
        "t": "text",
        "v": " on the "
       },
       {
        "t": "bold",
        "v": "Frame"
       },
       {
        "t": "text",
        "v": " tab, drag where the drawing was, and pick your file."
       }
      ],
      [
       {
        "t": "bold",
        "v": "A long title:"
       },
       {
        "t": "text",
        "v": " text that does not fit its frame is cut off. The "
       },
       {
        "t": "bold",
        "v": "Frames"
       },
       {
        "t": "text",
        "v": " list warns you. Make the frame taller or the letters smaller."
       }
      ],
      [
       {
        "t": "bold",
        "v": "A cover for a report you already have:"
       },
       {
        "t": "text",
        "v": " make a report from the template, then copy your text into it. Or add the cover to your file as a document of its own ("
       },
       {
        "t": "bold",
        "v": "+ New"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "From a template…"
       },
       {
        "t": "text",
        "v": ") and export the group as one PDF. See "
       },
       {
        "t": "link",
        "v": "Keep several documents in one file",
        "to": "several-documents"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make your own template"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The file "
      },
      {
       "t": "bold",
       "v": "TEMPLATE-GUIDE.md"
      },
      {
       "t": "text",
       "v": " in the templates folder explains every part of a template: text, tables, charts, live values, styles and the look. It is written so that you can give it to an AI model such as Claude or ChatGPT with your request, for example \"a letter for our branch with our logo, the date, the customer's name and account number\", and get a template back."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Then check it. In the DocuGrid folder, open a Command Prompt and type:"
      }
     ]
    },
    {
     "t": "pre",
     "v": "dgd template check C:\\Templates\\my-letter.json"
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "It says \"The template is fine.\", or lists each problem and where it is. Paste the list back to the AI model and ask it to fix them all. "
      },
      {
       "t": "bold",
       "v": "From template"
      },
      {
       "t": "text",
       "v": " does the same check and shows the same list."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To see your template in the list, put its folder in DocuGrid's "
      },
      {
       "t": "bold",
       "v": "templates"
      },
      {
       "t": "text",
       "v": " folder. When you move to a new version of DocuGrid, copy your own templates over to the new version's folder."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "Tip: Keep each template in its own folder, with its pictures next to it."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Put your own figures in"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A template can come with tables, charts and live values, filled with sample figures. A bar at the top names the tables that still have them."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Show"
       },
       {
        "t": "text",
        "v": " on the bar. The first of those tables opens in "
       },
       {
        "t": "bold",
        "v": "Tables & Calc"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type your figures over the samples, or paste them in. The charts and the values in the text follow."
       }
      ],
      [
       {
        "t": "text",
        "v": "If the template has pivot tables, click "
       },
       {
        "t": "bold",
        "v": "Refresh All Data"
       },
       {
        "t": "text",
        "v": " at the top to work them out again."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If a table is right as it is, click "
      },
      {
       "t": "bold",
       "v": "Keep these figures"
      },
      {
       "t": "text",
       "v": ". An exported PDF or Word file also tells you while sample figures are left."
      }
     ]
    }
   ]
  },
  "several-documents": {
   "title": "Keep several documents in one file",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A report file can hold more than one document, the way an Excel file holds sheets: a quarterly report, the monthly ones and a board memo, all made from the same numbers. They share the file's tables, charts, data and look. Each has its own text, comments and settings."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The Documents panel"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "Documents"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "View"
      },
      {
       "t": "text",
       "v": " tab. The panel opens left of the outline and lists the file's documents, in groups."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Open one:"
       },
       {
        "t": "text",
        "v": " click its name. "
       },
       {
        "t": "bold",
        "v": "Undo"
       },
       {
        "t": "text",
        "v": " then takes back what you typed in that document, and changes to what all of them share."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Add one:"
       },
       {
        "t": "text",
        "v": " click "
       },
       {
        "t": "bold",
        "v": "+ New"
       },
       {
        "t": "text",
        "v": ", then "
       },
       {
        "t": "bold",
        "v": "Empty document…"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "From a template…"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Rename it:"
       },
       {
        "t": "text",
        "v": " press "
       },
       {
        "t": "code",
        "v": "F2"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Move it:"
       },
       {
        "t": "text",
        "v": " drag it, or press "
       },
       {
        "t": "code",
        "v": "Alt+Shift+Up"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "code",
        "v": "Alt+Shift+Down"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Everything else:"
       },
       {
        "t": "text",
        "v": " right-click a document or a group for its menu, with "
       },
       {
        "t": "bold",
        "v": "Duplicate"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Move to group…"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Delete"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A document you delete can come back until you close the report: click "
      },
      {
       "t": "bold",
       "v": "Bring it back"
      },
      {
       "t": "text",
       "v": " at the foot of the panel."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Give each document its own numbers"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A "
      },
      {
       "t": "bold",
       "v": "document setting"
      },
      {
       "t": "text",
       "v": " is a named value, such as the period. What reads it shows each document's own numbers."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Open the document and click "
       },
       {
        "t": "bold",
        "v": "File"
       },
       {
        "t": "text",
        "v": ", then "
       },
       {
        "t": "bold",
        "v": "Document settings…"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type a name, such as "
       },
       {
        "t": "italic",
        "v": "Period"
       },
       {
        "t": "text",
        "v": ", and its value, such as "
       },
       {
        "t": "italic",
        "v": "Q4 2026"
       },
       {
        "t": "text",
        "v": ". Click "
       },
       {
        "t": "bold",
        "v": "Save settings"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "In the text, insert the live value "
       },
       {
        "t": "code",
        "v": "Settings[Period]"
       },
       {
        "t": "text",
        "v": ". Formulas in Tables & Calc can read it too."
       }
      ],
      [
       {
        "t": "text",
        "v": "In the Data Panel, add a "
       },
       {
        "t": "bold",
        "v": "Filter rows"
       },
       {
        "t": "text",
        "v": " step and pick "
       },
       {
        "t": "bold",
        "v": "Setting: Period"
       },
       {
        "t": "text",
        "v": " in place of a value. Tables and charts made from that view then show the rows of that period."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A new document starts with the settings of the one that was open. Change them there, and the first document keeps its own."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Give a document its own look"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "When a file has several documents, "
      },
      {
       "t": "bold",
       "v": "Report look"
      },
      {
       "t": "text",
       "v": " and the style windows ask where a change goes: the whole file, or only this document. A document keeps only what you changed for it and follows the file in the rest. "
      },
      {
       "t": "bold",
       "v": "Back to the file's look"
      },
      {
       "t": "text",
       "v": " takes your changes back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Export or print a group as one file"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Right-click the group in the Documents panel and click "
       },
       {
        "t": "bold",
        "v": "Export as one file…"
       },
       {
        "t": "text",
        "v": ". "
       },
       {
        "t": "bold",
        "v": "Publish"
       },
       {
        "t": "text",
        "v": " opens with the group chosen."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick whether page, table and figure numbers start again in each document or run on."
       }
      ],
      [
       {
        "t": "text",
        "v": "Tick a cover or a contents list for the group if you want one."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Export PDF…"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Export Word copy (.docx)…"
       },
       {
        "t": "text",
        "v": ". "
       },
       {
        "t": "bold",
        "v": "Print…"
       },
       {
        "t": "text",
        "v": " is there too."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The PDF is one file to sign and check, however many documents are in it."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "A file with several documents can't be opened by an older DocuGrid. It says that a newer version made the file."
      }
     ]
    }
   ]
  },
  "calc-basics": {
   "title": "Work with cells in Tables & Calc",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Tables & Calc"
      },
      {
       "t": "text",
       "v": " is DocuGrid's spreadsheet. It works like Excel: a grid of cells in rows (1, 2, 3…) and columns (A, B, C…). Open it from the second icon on the left strip."
      }
     ]
    },
    {
     "t": "img",
     "alt": "Tables & Calc: the Table Navigator on the left, the grid in the middle, and Referenced By on the right",
     "src": "img/calc.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Type in cells"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click a cell. Its address, such as "
       },
       {
        "t": "bold",
        "v": "B3"
       },
       {
        "t": "text",
        "v": ", shows in the box at the top left (the name box)."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type a number or some words. Press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": " to go down a row, or "
       },
       {
        "t": "code",
        "v": "Tab"
       },
       {
        "t": "text",
        "v": " to go right."
       }
      ],
      [
       {
        "t": "text",
        "v": "To change a cell, click it and type in the long box at the top (the formula bar), then press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To bring in cells from Excel, copy them in Excel, click the top-left cell here and press "
      },
      {
       "t": "code",
       "v": "Ctrl+V"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Copy, cut and paste cells"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Copy with "
      },
      {
       "t": "code",
       "v": "Ctrl+C"
      },
      {
       "t": "text",
       "v": " or cut with "
      },
      {
       "t": "code",
       "v": "Ctrl+X"
      },
      {
       "t": "text",
       "v": ", click the first cell of the new place and press "
      },
      {
       "t": "code",
       "v": "Ctrl+V"
      },
      {
       "t": "text",
       "v": ". Formulas come along, and copied ones point at the cells beside their new place, as in Excel. "
      },
      {
       "t": "bold",
       "v": "Paste"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab ("
      },
      {
       "t": "code",
       "v": "Ctrl+Alt+V"
      },
      {
       "t": "text",
       "v": ") can paste only the formulas, the values or the look, or turn rows into columns."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Formulas"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A formula starts with "
      },
      {
       "t": "code",
       "v": "="
      },
      {
       "t": "text",
       "v": " and works out a value, like in Excel."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click the cell for the answer and type "
       },
       {
        "t": "code",
        "v": "="
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click a cell to add it, type "
       },
       {
        "t": "code",
        "v": "+"
       },
       {
        "t": "text",
        "v": ", click another cell, and press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": ". The cell shows the answer, for example "
       },
       {
        "t": "code",
        "v": "=B2+B3"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "To add up a column, type "
       },
       {
        "t": "code",
        "v": "=SUM("
       },
       {
        "t": "text",
        "v": " then drag over the cells, type "
       },
       {
        "t": "code",
        "v": ")"
       },
       {
        "t": "text",
        "v": " and press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "On the "
      },
      {
       "t": "bold",
       "v": "Formulas"
      },
      {
       "t": "text",
       "v": " tab, "
      },
      {
       "t": "bold",
       "v": "AutoSum"
      },
      {
       "t": "text",
       "v": " adds up the numbers above or to the left, and "
      },
      {
       "t": "bold",
       "v": "Insert function"
      },
      {
       "t": "text",
       "v": " ("
      },
      {
       "t": "code",
       "v": "Shift+F3"
      },
      {
       "t": "text",
       "v": ") helps you find any function by name or group. The function buttons there list them by kind, as in Excel."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "If a workbook uses a function DocuGrid cannot work out, "
      },
      {
       "t": "bold",
       "v": "Unsupported"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Formulas"
      },
      {
       "t": "text",
       "v": " tab lists it."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make numbers look right"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Select the cells, then on the "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab pick a number format:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "1,234.56"
       },
       {
        "t": "text",
        "v": " two decimals, "
       },
       {
        "t": "bold",
        "v": "1,235"
       },
       {
        "t": "text",
        "v": " whole thousands, "
       },
       {
        "t": "bold",
        "v": "Percent"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Taka"
       },
       {
        "t": "text",
        "v": " (৳), "
       },
       {
        "t": "bold",
        "v": "Accounting"
       },
       {
        "t": "text",
        "v": " (negatives in brackets, zero as a dash) or "
       },
       {
        "t": "bold",
        "v": "Date"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "More decimals"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Fewer decimals"
       },
       {
        "t": "text",
        "v": " add or take away one decimal place."
       }
      ],
      [
       {
        "t": "text",
        "v": "An exact half is shown rounded away from zero, as in Excel: with one decimal 105.25 shows as 105.3, and -105.25 as -105.3. Only what you see is rounded; formulas use the whole number."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Bold"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Italic"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Fill"
       },
       {
        "t": "text",
        "v": " colour and alignment are on the same tab."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Sheets"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A workbook can have many sheets. The "
      },
      {
       "t": "bold",
       "v": "Table Navigator"
      },
      {
       "t": "text",
       "v": " on the left lists them with their tables."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab, "
       },
       {
        "t": "bold",
        "v": "Sheet:"
       },
       {
        "t": "text",
        "v": " add a sheet."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Sheet"
       },
       {
        "t": "text",
        "v": " tab: "
       },
       {
        "t": "bold",
        "v": "Rename"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Duplicate"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Move up"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Move down"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Hidden background sheets"
       },
       {
        "t": "text",
        "v": " lists sheets kept out of sight. Their tables still work in the report."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Undo in Calc"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "Undo"
      },
      {
       "t": "text",
       "v": " in the top bar step back through the changes to Calc and the charts, newest first, and leave your text alone. Hold the mouse over "
      },
      {
       "t": "bold",
       "v": "Undo"
      },
      {
       "t": "text",
       "v": " to see what it will take back. In the other panels "
      },
      {
       "t": "bold",
       "v": "Undo"
      },
      {
       "t": "text",
       "v": " takes back your last change of any kind."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next, turn your cells into a table that the report can use: "
      },
      {
       "t": "link",
       "v": "Make tables and put them in the report",
       "to": "calc-tables"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "calc-tables": {
   "title": "Make tables and put them in the report",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A "
      },
      {
       "t": "bold",
       "v": "table"
      },
      {
       "t": "text",
       "v": " is a block of cells with a name and a header row, such as "
      },
      {
       "t": "italic",
       "v": "Deposits"
      },
      {
       "t": "text",
       "v": " with the columns "
      },
      {
       "t": "italic",
       "v": "Branch"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "italic",
       "v": "Amount"
      },
      {
       "t": "text",
       "v": ". Once cells are a table, the report can show it, chart it and quote its numbers, and it keeps up when the numbers change."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make a table from cells"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "In "
       },
       {
        "t": "bold",
        "v": "Tables & Calc"
       },
       {
        "t": "text",
        "v": ", drag over the cells, including the row of column names at the top."
       }
      ],
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab, click "
       },
       {
        "t": "bold",
        "v": "Table"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type a name, such as "
       },
       {
        "t": "italic",
        "v": "Deposits"
       },
       {
        "t": "text",
        "v": ", and click "
       },
       {
        "t": "bold",
        "v": "Create"
       },
       {
        "t": "text",
        "v": ". Names start with an English letter and use only English letters, digits, "
       },
       {
        "t": "code",
        "v": "_"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "."
       },
       {
        "t": "text",
        "v": ", with no spaces."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The table now shows in the "
      },
      {
       "t": "bold",
       "v": "Table Navigator"
      },
      {
       "t": "text",
       "v": " with its number of rows."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make a table from the document"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "You do not have to leave the page you are writing."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "In the Document panel, click where the table should go."
       }
      ],
      [
       {
        "t": "text",
        "v": "On the "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab, click "
       },
       {
        "t": "bold",
        "v": "New table"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Give it a name and a number of columns and rows, or paste cells copied from Excel into the box. Leave "
       },
       {
        "t": "bold",
        "v": "The first pasted row holds the column names"
       },
       {
        "t": "text",
        "v": " ticked if it does."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Create table"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The table appears in the report. DocuGrid keeps it in Tables & Calc on a sheet called "
      },
      {
       "t": "bold",
       "v": "Document tables"
      },
      {
       "t": "text",
       "v": ". To change its numbers, click "
      },
      {
       "t": "bold",
       "v": "Open in Calc"
      },
      {
       "t": "text",
       "v": " on the table in the report; "
      },
      {
       "t": "bold",
       "v": "← Back to document"
      },
      {
       "t": "text",
       "v": " brings you back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Put an existing table in the report"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "In the Document panel, click where it should go, then on the "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab click "
       },
       {
        "t": "bold",
        "v": "Table"
       },
       {
        "t": "text",
        "v": " and pick it."
       }
      ],
      [
       {
        "t": "text",
        "v": "Or, in Tables & Calc, click a cell in the table and click "
       },
       {
        "t": "bold",
        "v": "Insert this table in the report"
       },
       {
        "t": "text",
        "v": " on the right."
       }
      ]
     ]
    },
    {
     "t": "img",
     "alt": "A table from Calc shown in the report",
     "src": "img/doc-table.jpg"
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To give it a caption, click in the table and click "
      },
      {
       "t": "bold",
       "v": "Caption"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Table"
      },
      {
       "t": "text",
       "v": " tab."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Change a table on the pages"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click a cell of the table in the report. The "
      },
      {
       "t": "bold",
       "v": "Table"
      },
      {
       "t": "text",
       "v": " tab comes up at the end of the ribbon:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Rows and columns:"
       },
       {
        "t": "text",
        "v": " add a row or column beside the cell, or delete the cell's own."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Merge:"
       },
       {
        "t": "text",
        "v": " join the cell with the one on the right or below, or make it single cells again."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Fit on the page:"
       },
       {
        "t": "text",
        "v": " keep the table inside the margins, turn the page when the table is wide, or repeat the column names on each page."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Lines:"
       },
       {
        "t": "text",
        "v": " lines round every cell, between the rows, at the header and end, or none."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Open in Calc:"
       },
       {
        "t": "text",
        "v": " formulas, colours and column names are changed there."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Remove:"
       },
       {
        "t": "text",
        "v": " takes the table out of the report. It stays in Tables & Calc."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A right-click on the cell has most of these too. "
      },
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " takes back each one."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "See where a table is used"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click a cell in a table. On the right, "
      },
      {
       "t": "bold",
       "v": "Referenced By"
      },
      {
       "t": "text",
       "v": " lists every place the report uses it. Check it before you change a table, so you know what will move."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Change a table in Tables & Calc"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In "
      },
      {
       "t": "bold",
       "v": "Tables & Calc"
      },
      {
       "t": "text",
       "v": ", click a cell in the table and open the "
      },
      {
       "t": "bold",
       "v": "Table"
      },
      {
       "t": "text",
       "v": " tab there:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Rename:"
       },
       {
        "t": "text",
        "v": " gives the table a new name. Every value, table and chart in the report that uses it is renamed too, in one step that one "
       },
       {
        "t": "code",
        "v": "Ctrl+Z"
       },
       {
        "t": "text",
        "v": " takes back."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Resize:"
       },
       {
        "t": "text",
        "v": " adds or takes away rows and columns."
       }
      ],
      [
       {
        "t": "bold",
        "v": "To range:"
       },
       {
        "t": "text",
        "v": " keeps the cells but stops them being a table. Anything in the report that used it will need fixing."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Delete:"
       },
       {
        "t": "text",
        "v": " deletes the table."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Borders, colours and merged cells"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Select cells in "
      },
      {
       "t": "bold",
       "v": "Tables & Calc"
      },
      {
       "t": "text",
       "v": " and use the "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab there. The report, the PDF and the Word copy show the same look."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Borders:"
       },
       {
        "t": "text",
        "v": " pick a line and a colour, then the sides. The window stays open until "
       },
       {
        "t": "bold",
        "v": "Done"
       },
       {
        "t": "text",
        "v": ". For a total, use "
       },
       {
        "t": "bold",
        "v": "Thin"
       },
       {
        "t": "text",
        "v": " at the "
       },
       {
        "t": "bold",
        "v": "Top"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Double"
       },
       {
        "t": "text",
        "v": " at the "
       },
       {
        "t": "bold",
        "v": "Bottom"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Text colour"
       },
       {
        "t": "text",
        "v": ", and "
       },
       {
        "t": "bold",
        "v": "Top"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Middle"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Bottom"
       },
       {
        "t": "text",
        "v": " for where text stands in a tall row."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Merge:"
       },
       {
        "t": "text",
        "v": " "
       },
       {
        "t": "bold",
        "v": "Merge and centre"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Merge across"
       },
       {
        "t": "text",
        "v": " (each row by itself) or "
       },
       {
        "t": "bold",
        "v": "Unmerge cells"
       },
       {
        "t": "text",
        "v": ". Only the first cell keeps its content. Column names can be merged with each other, but not with the rows under them."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "For the light lines that every table has, click in the table on the pages and pick one under "
      },
      {
       "t": "bold",
       "v": "Lines"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Table"
      },
      {
       "t": "text",
       "v": " tab."
      }
     ]
    }
   ]
  },
  "live-values": {
   "title": "Put live numbers in your sentences",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A "
      },
      {
       "t": "bold",
       "v": "live value"
      },
      {
       "t": "text",
       "v": " is a number in a sentence that comes from Tables & Calc, such as "
      },
      {
       "t": "italic",
       "v": "Deposits grew to ৳ 1,245 crore"
      },
      {
       "t": "text",
       "v": ". When the number in Calc changes, the sentence changes with it. You never copy numbers by hand, so the text and the tables always agree."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The easy way: name the cell"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "In "
       },
       {
        "t": "bold",
        "v": "Tables & Calc"
       },
       {
        "t": "text",
        "v": ", click the cell with the number."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type a name in the name box at the top left, such as "
       },
       {
        "t": "italic",
        "v": "TotalDeposits"
       },
       {
        "t": "text",
        "v": ", and press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": ". (Or use "
       },
       {
        "t": "bold",
        "v": "Name cells"
       },
       {
        "t": "text",
        "v": " on the "
       },
       {
        "t": "bold",
        "v": "Formulas"
       },
       {
        "t": "text",
        "v": " tab.)"
       }
      ],
      [
       {
        "t": "text",
        "v": "Go back to the Document panel and click in a sentence where the number should go."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type "
       },
       {
        "t": "code",
        "v": "="
       },
       {
        "t": "text",
        "v": ". A small box opens."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type the name, "
       },
       {
        "t": "italic",
        "v": "TotalDeposits"
       },
       {
        "t": "text",
        "v": ". The box shows "
       },
       {
        "t": "bold",
        "v": "Value now:"
       },
       {
        "t": "text",
        "v": " and the number."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Insert value"
       },
       {
        "t": "text",
        "v": ", or press "
       },
       {
        "t": "code",
        "v": "Enter"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The number appears in a shaded box in the sentence. In the PDF it looks like ordinary text."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The box for a live value, showing the value of the name typed",
     "src": "img/live-value.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Other ways to point at a number"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In the same box you can type:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "A cell on a sheet, such as "
       },
       {
        "t": "code",
        "v": "Summary!C2"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "A setting of the document, such as "
       },
       {
        "t": "code",
        "v": "Settings[Period]"
       },
       {
        "t": "text",
        "v": ". See "
       },
       {
        "t": "link",
        "v": "Keep several documents in one file",
        "to": "several-documents"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "A column of a table, such as "
       },
       {
        "t": "code",
        "v": "Capital[Total]"
       },
       {
        "t": "text",
        "v": ", when it holds one value. Click a table's column in the list under the box to fill it in."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If the box says the reference "
      },
      {
       "t": "bold",
       "v": "does not resolve to one value"
      },
      {
       "t": "text",
       "v": ", it points at more than one cell, or at nothing. Pick one cell instead."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To type an ordinary = sign, press "
      },
      {
       "t": "code",
       "v": "Esc"
      },
      {
       "t": "text",
       "v": " when the box opens."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If the name is not there at all, a message lists the names you can use: "
      },
      {
       "t": "italic",
       "v": "No table called Deposits. Tables here: Loans."
      },
      {
       "t": "text",
       "v": " Nothing is put in until the name is right."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "When rows and columns move"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A value that points at a cell follows it. Insert a row above "
      },
      {
       "t": "code",
       "v": "Summary!C2"
      },
      {
       "t": "text",
       "v": ", and the value says "
      },
      {
       "t": "code",
       "v": "Summary!C3"
      },
      {
       "t": "text",
       "v": " and shows the same number. The same goes for columns, for names, and for every document in the file."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "It does not follow a cell that you cut and paste elsewhere, or numbers that you sort. Name the cell, or use a table's column, when the numbers may move like that."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "When a value breaks"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If someone deletes the table or cell a value uses, the value shows as broken ("
      },
      {
       "t": "bold",
       "v": "#REF!"
      },
      {
       "t": "text",
       "v": " when its row or column was deleted), never as another number, and the top bar says how many things are "
      },
      {
       "t": "bold",
       "v": "to fix before export"
      },
      {
       "t": "text",
       "v": ". The PDF cannot be made until they are fixed. See "
      },
      {
       "t": "link",
       "v": "Export or print a report",
       "to": "export-pdf"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Add a small chart in the sentence"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A sparkline is a chart the size of a word. On the "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " tab, click "
      },
      {
       "t": "bold",
       "v": "Sparkline"
      },
      {
       "t": "text",
       "v": ", pick a column of numbers or type a range such as "
      },
      {
       "t": "code",
       "v": "Sheet1!B2:M2"
      },
      {
       "t": "text",
       "v": ", choose a line or bars, and click "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": ". It follows the numbers in Tables & Calc. Double-click it to change it."
      }
     ]
    }
   ]
  },
  "charts": {
   "title": "Make a chart",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A chart draws the numbers of a table. It follows the table: when the numbers change, the chart is drawn again."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make a chart from a table"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "In "
       },
       {
        "t": "bold",
        "v": "Tables & Calc"
       },
       {
        "t": "text",
        "v": ", select the columns you want to chart inside a table. Include the column with the labels, such as "
       },
       {
        "t": "italic",
        "v": "Branch"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Create Chart from Selection"
       },
       {
        "t": "text",
        "v": " at the top right."
       }
      ],
      [
       {
        "t": "text",
        "v": "The chart maker opens on the right. Check it in four steps:"
       },
       {
        "t": "text",
        "v": " 1. "
       },
       {
        "t": "bold",
        "v": "Data:"
       },
       {
        "t": "text",
        "v": " the "
       },
       {
        "t": "bold",
        "v": "Source"
       },
       {
        "t": "text",
        "v": " table, the "
       },
       {
        "t": "bold",
        "v": "Labels (x axis)"
       },
       {
        "t": "text",
        "v": " column, and the "
       },
       {
        "t": "bold",
        "v": "Values"
       },
       {
        "t": "text",
        "v": " columns to draw. Every column you selected is ticked, so untick any column that holds words, such as "
       },
       {
        "t": "italic",
        "v": "Month"
       },
       {
        "t": "text",
        "v": ". If the table has a Total row, leave "
       },
       {
        "t": "bold",
        "v": "Leave out Total rows"
       },
       {
        "t": "text",
        "v": " ticked."
       },
       {
        "t": "text",
        "v": " 2. "
       },
       {
        "t": "bold",
        "v": "Type:"
       },
       {
        "t": "text",
        "v": " pick a kind of chart."
       },
       {
        "t": "text",
        "v": " 3. "
       },
       {
        "t": "bold",
        "v": "Details:"
       },
       {
        "t": "text",
        "v": " a "
       },
       {
        "t": "bold",
        "v": "Chart name"
       },
       {
        "t": "text",
        "v": " to find it later, a "
       },
       {
        "t": "bold",
        "v": "Chart title"
       },
       {
        "t": "text",
        "v": " shown above it, and an optional "
       },
       {
        "t": "bold",
        "v": "Caption"
       },
       {
        "t": "text",
        "v": " under it. Tick "
       },
       {
        "t": "bold",
        "v": "Show data labels"
       },
       {
        "t": "text",
        "v": " to print each number on the chart."
       },
       {
        "t": "text",
        "v": " 4. "
       },
       {
        "t": "bold",
        "v": "Preview:"
       },
       {
        "t": "text",
        "v": " shows the chart as it will look."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Insert chart"
       },
       {
        "t": "text",
        "v": ". The chart goes into the report where the cursor was."
       }
      ]
     ]
    },
    {
     "t": "img",
     "alt": "The chart maker: data, type, details and a live preview",
     "src": "img/chart-maker.jpg"
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "You can also start from the Document panel: "
      },
      {
       "t": "bold",
       "v": "Chart"
      },
      {
       "t": "text",
       "v": " on the "
      },
      {
       "t": "bold",
       "v": "Insert"
      },
      {
       "t": "text",
       "v": " tab, or from the "
      },
      {
       "t": "bold",
       "v": "Data Panel"
      },
      {
       "t": "text",
       "v": ": "
      },
      {
       "t": "bold",
       "v": "Chart this data"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Which kind of chart?"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Bar"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Horizontal bar:"
       },
       {
        "t": "text",
        "v": " compare amounts, such as deposits by branch."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Stacked bar:"
       },
       {
        "t": "text",
        "v": " show how parts add up to a whole in each bar."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Line:"
       },
       {
        "t": "text",
        "v": " show a change over time, such as month by month."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Bar + line:"
       },
       {
        "t": "text",
        "v": " amounts as bars with a rate as a line on its own scale."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Waterfall:"
       },
       {
        "t": "text",
        "v": " show how a starting number rises and falls to an end number."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Pie"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Donut:"
       },
       {
        "t": "text",
        "v": " show shares of one whole, with only a few parts."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Heatmap:"
       },
       {
        "t": "text",
        "v": " colour a grid of numbers, such as branches by month."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Scatter:"
       },
       {
        "t": "text",
        "v": " show how two numbers move together."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The Charts panel"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Charts"
      },
      {
       "t": "text",
       "v": " panel (third icon on the left) lists every chart in the report, whether it is in the document or "
      },
      {
       "t": "bold",
       "v": "Not placed yet"
      },
      {
       "t": "text",
       "v": ". Pick a chart to see it and where its numbers come from, then:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Edit chart:"
       },
       {
        "t": "text",
        "v": " opens the chart maker again."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Rename"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Duplicate"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Go to in document:"
       },
       {
        "t": "text",
        "v": " jumps to it in the report."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Insert into document:"
       },
       {
        "t": "text",
        "v": " puts it in the report."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Delete:"
       },
       {
        "t": "text",
        "v": " if the chart is in the report, DocuGrid asks first and removes it from there too."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "+ New chart"
      },
      {
       "t": "text",
       "v": " makes a chart without placing it yet, and "
      },
      {
       "t": "bold",
       "v": "+ Pivot chart"
      },
      {
       "t": "text",
       "v": " makes one from a pivot table (see "
      },
      {
       "t": "link",
       "v": "Summarise with a pivot table",
       "to": "pivots"
      },
      {
       "t": "text",
       "v": ")."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "code",
       "v": "Ctrl+Z"
      },
      {
       "t": "text",
       "v": " in the Charts panel takes back chart changes."
      }
     ]
    }
   ]
  },
  "data-sources": {
   "title": "Bring in data",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The "
      },
      {
       "t": "bold",
       "v": "Data Panel"
      },
      {
       "t": "text",
       "v": " (the cylinder icon on the left) is where rows of data come into the report: a CSV file, an Excel workbook, a Parquet file, rows you paste, or a table from Calc. Each one is a "
      },
      {
       "t": "bold",
       "v": "data source"
      },
      {
       "t": "text",
       "v": ". You can clean and shape a source, then send it to Calc, where the report uses it."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The Data Panel: sources on the left, the rows in the middle, and the Applied Steps on the right",
     "src": "img/data.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Paste rows"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The quickest way to start."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "+ Paste"
       },
       {
        "t": "text",
        "v": " in "
       },
       {
        "t": "bold",
        "v": "Sources"
       },
       {
        "t": "text",
        "v": " on the left."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type a "
       },
       {
        "t": "bold",
        "v": "Name"
       },
       {
        "t": "text",
        "v": ", such as "
       },
       {
        "t": "italic",
        "v": "Deposits"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Copy rows in Excel or a web page, click in the big box and press "
       },
       {
        "t": "code",
        "v": "Ctrl+V"
       },
       {
        "t": "text",
        "v": ". The first row should be the column names."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Add"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The rows show in the middle, with their count at the top."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Link a file"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "+ CSV"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "+ Excel"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "+ Parquet"
       },
       {
        "t": "text",
        "v": ", and pick the file."
       }
      ],
      [
       {
        "t": "text",
        "v": "DocuGrid lists the file's columns, each with its type (whole number, number, text…) and a few of its values. Untick the columns you do not need, and change a type if it is wrong. Then click "
       },
       {
        "t": "bold",
        "v": "Add file"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A linked file is read again each time you click "
      },
      {
       "t": "bold",
       "v": "Refresh All Data"
      },
      {
       "t": "text",
       "v": " in the top bar, so the report can be updated each month by saving the new file over the old one."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "When someone sends you a report with linked files"
      },
      {
       "t": "text",
       "v": ", a yellow bar asks before anything is read from your computer. Click "
      },
      {
       "t": "bold",
       "v": "Review"
      },
      {
       "t": "text",
       "v": " to see each file, then "
      },
      {
       "t": "bold",
       "v": "Allow"
      },
      {
       "t": "text",
       "v": " the ones you expect. This stops a report from quietly reading your files."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Use a Calc table as a source"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "+ Calc table"
      },
      {
       "t": "text",
       "v": ", pick the table and click "
      },
      {
       "t": "bold",
       "v": "Use table"
      },
      {
       "t": "text",
       "v": ". Its rows can then be shaped like any other source."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Look at the columns"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Summarise columns"
      },
      {
       "t": "text",
       "v": " lists each column with its type, how many cells are filled or empty, how many different values it has, and its lowest and highest values. It is a quick way to spot problems before you use the data."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Send the data to Calc"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The report uses data through Calc tables."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Pick the source on the left."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Send to Calc Table →"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type a table name and click "
       },
       {
        "t": "bold",
        "v": "OK"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The rows become a Calc table that you can put in the report, chart or quote. A table sent to Calc can hold up to 50,000 rows; for more, shape the data first, for example with "
      },
      {
       "t": "bold",
       "v": "Group and summarise"
      },
      {
       "t": "text",
       "v": " (see "
      },
      {
       "t": "link",
       "v": "Clean and shape data with steps",
       "to": "data-steps"
      },
      {
       "t": "text",
       "v": ")."
      }
     ]
    }
   ]
  },
  "data-steps": {
   "title": "Clean and shape data with steps",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Data rarely comes ready to use. In the Data Panel you fix it with "
      },
      {
       "t": "bold",
       "v": "Applied Steps"
      },
      {
       "t": "text",
       "v": ": a list of small changes, such as \"keep only Dhaka rows\" or \"sort by amount\", done in order. The original file is never changed. Each time the data is read again, the same steps run again, so next month's file comes out shaped the same way."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Add a step"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Pick the source on the left."
       }
      ],
      [
       {
        "t": "text",
        "v": "On the right, open "
       },
       {
        "t": "bold",
        "v": "+ Add a step…"
       },
       {
        "t": "text",
        "v": " and pick what to do, or use the buttons on the "
       },
       {
        "t": "bold",
        "v": "Transform"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Combine"
       },
       {
        "t": "text",
        "v": " tabs of the ribbon."
       }
      ],
      [
       {
        "t": "text",
        "v": "Fill in the small form, for example the column to sort by."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Add step"
       },
       {
        "t": "text",
        "v": ". The rows in the middle change at once."
       }
      ]
     ]
    },
    {
     "t": "img",
     "alt": "Applied Steps on the right, with the rows after the steps in the middle",
     "src": "img/data-steps.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The steps you will use most"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Filter rows:"
       },
       {
        "t": "text",
        "v": " keep only the rows you want, such as one branch or amounts above a limit."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Keep columns"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Remove columns:"
       },
       {
        "t": "text",
        "v": " drop columns you do not need."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Rename a column:"
       },
       {
        "t": "text",
        "v": " give a column a clearer name."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Sort:"
       },
       {
        "t": "text",
        "v": " put rows in order; tick "
       },
       {
        "t": "bold",
        "v": "Largest first"
       },
       {
        "t": "text",
        "v": " in the form to turn it round."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Group and summarise:"
       },
       {
        "t": "text",
        "v": " add up, count or average by a column (or take the first or last value, in the order of the rows), such as total deposits per branch. This turns thousands of rows into a short table."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Add a calculated column:"
       },
       {
        "t": "text",
        "v": " work out a new column from others, such as a rate."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Remove duplicate rows"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Fill down"
       },
       {
        "t": "text",
        "v": " (fill empty cells from the row above) and "
       },
       {
        "t": "bold",
        "v": "Replace values"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Merge with another source:"
       },
       {
        "t": "text",
        "v": " bring in columns from another source where a column matches, such as a region for each branch. The step says how many rows matched, so you can see at once if some did not."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Append another source:"
       },
       {
        "t": "text",
        "v": " add the rows of another source with the same columns, such as this month after last month."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Running total, rank…:"
       },
       {
        "t": "text",
        "v": " running totals, ranks and each row's share of the total."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Change, switch off or move a step"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Hold the mouse over a step to see its buttons:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Edit this step:"
       },
       {
        "t": "text",
        "v": " opens its form again. Click "
       },
       {
        "t": "bold",
        "v": "Save step"
       },
       {
        "t": "text",
        "v": " when done."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Switch off"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Switch on:"
       },
       {
        "t": "text",
        "v": " see the data without the step, without deleting it."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Move up"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Move down:"
       },
       {
        "t": "text",
        "v": " change the order."
       }
      ],
      [
       {
        "t": "bold",
        "v": "✕ Remove this step:"
       },
       {
        "t": "text",
        "v": " deletes it."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click a step to see the rows as they were at that point. "
      },
      {
       "t": "bold",
       "v": "Show all steps"
      },
      {
       "t": "text",
       "v": " goes back to the end."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Work with text: the Steps Editor and the SQL Editor"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Both are on the "
      },
      {
       "t": "bold",
       "v": "Editors"
      },
      {
       "t": "text",
       "v": " tab, for people who like to write rather than click. Neither can read files or change anything outside the report."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "The "
       },
       {
        "t": "bold",
        "v": "Steps Editor"
       },
       {
        "t": "text",
        "v": " shows all the steps of a source as text."
       }
      ],
      [
       {
        "t": "text",
        "v": "The "
       },
       {
        "t": "bold",
        "v": "SQL Editor"
       },
       {
        "t": "text",
        "v": " runs SQL queries over your sources."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In both:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Suggestions"
       },
       {
        "t": "text",
        "v": " come up as you type. Any part of a name will do: "
       },
       {
        "t": "code",
        "v": "amount"
       },
       {
        "t": "text",
        "v": " finds "
       },
       {
        "t": "italic",
        "v": "Total_Amount"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Find"
       },
       {
        "t": "text",
        "v": " ("
       },
       {
        "t": "code",
        "v": "Ctrl+F"
       },
       {
        "t": "text",
        "v": ") finds words in the text, and "
       },
       {
        "t": "code",
        "v": "Ctrl+H"
       },
       {
        "t": "text",
        "v": " replaces them."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Tidy up"
       },
       {
        "t": "text",
        "v": " sets the text out in neat lines. "
       },
       {
        "t": "code",
        "v": "Ctrl+Z"
       },
       {
        "t": "text",
        "v": " takes that back, like any other change."
       }
      ],
      [
       {
        "t": "bold",
        "v": "⧉ Pop out"
       },
       {
        "t": "text",
        "v": " opens the editor in a window of its own. It sees sources that you add later."
       }
      ]
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Go back to a query you ran"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "History"
      },
      {
       "t": "text",
       "v": " in the SQL Editor and pick the query. The last 100 are kept, also after you close the report, once you have saved it."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "bold",
       "v": "The history travels with the file."
      },
      {
       "t": "text",
       "v": " Anyone you give the .dgd file to can read the queries. To take them out, click "
      },
      {
       "t": "bold",
       "v": "History"
      },
      {
       "t": "text",
       "v": " › "
      },
      {
       "t": "bold",
       "v": "Clear history"
      },
      {
       "t": "text",
       "v": " and save the report. PDF and Word copies never have them."
      }
     ]
    }
   ]
  },
  "pivots": {
   "title": "Summarise with a pivot table",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A "
      },
      {
       "t": "bold",
       "v": "pivot table"
      },
      {
       "t": "text",
       "v": " turns a long list into a short summary, such as total deposits by branch and month. You pick which columns go down the side, across the top, and in the middle."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Make a pivot table"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "In the "
       },
       {
        "t": "bold",
        "v": "Data Panel"
       },
       {
        "t": "text",
        "v": ", pick the source."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Pivot table"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "The builder lists the source's columns. Each has four small buttons that put it in an area:"
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "R"
       },
       {
        "t": "text",
        "v": " (Rows): the labels down the side, such as "
       },
       {
        "t": "italic",
        "v": "Branch"
       },
       {
        "t": "text",
        "v": "."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "C"
       },
       {
        "t": "text",
        "v": " (Columns): the labels across the top, such as "
       },
       {
        "t": "italic",
        "v": "Month"
       },
       {
        "t": "text",
        "v": "."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "V"
       },
       {
        "t": "text",
        "v": " (Values): the numbers in the middle, such as "
       },
       {
        "t": "italic",
        "v": "Amount"
       },
       {
        "t": "text",
        "v": ". Pick how to work them out next to the field, such as sum or count: see "
       },
       {
        "t": "bold",
        "v": "Ways to summarise"
       },
       {
        "t": "text",
        "v": " below."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "F"
       },
       {
        "t": "text",
        "v": " (Filters): a column to limit the rows, such as only some branches. Untick the values to leave out."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next to a field in Rows or Columns you can also group it and pick its order: see "
      },
      {
       "t": "bold",
       "v": "Group dates and numbers"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "Put the labels in order"
      },
      {
       "t": "text",
       "v": " below."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Below the areas, choose the totals:"
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "Total rows"
       },
       {
        "t": "text",
        "v": ": none, a grand total at the end, or a subtotal for each group too. "
       },
       {
        "t": "bold",
        "v": "Subtotals above their group"
       },
       {
        "t": "text",
        "v": " puts each one first, before the rows that it adds up."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "Total column"
       },
       {
        "t": "text",
        "v": ": a last column that adds up the others. It is there when a field is in Columns."
       }
      ],
      [
       {
        "t": "text",
        "v": "With two or more fields in Rows, choose the "
       },
       {
        "t": "bold",
        "v": "Layout in the report"
       },
       {
        "t": "text",
        "v": ":"
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "Tabular"
       },
       {
        "t": "text",
        "v": ": a column for each field. This is the usual one."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "Outline"
       },
       {
        "t": "text",
        "v": ": a column for each field, and a row of its own for each group's name."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "Compact"
       },
       {
        "t": "text",
        "v": ": all the labels in one column, each group's rows moved in under its name."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "Repeat labels in every row"
       },
       {
        "t": "text",
        "v": ": untick it to see each group's label only once."
       },
       {
        "t": "text",
        "v": " - "
       },
       {
        "t": "bold",
        "v": "Blank line after each group"
       },
       {
        "t": "text",
        "v": " sets the groups apart."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Create pivot table"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "img",
     "alt": "The pivot table builder with fields placed in Rows, Columns and Values",
     "src": "img/pivot.jpg"
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The pivot table appears as a new source, such as "
      },
      {
       "t": "italic",
       "v": "Pivot of Sales"
      },
      {
       "t": "text",
       "v": ". Send it to Calc to use it in the report: see "
      },
      {
       "t": "link",
       "v": "Bring in data",
       "to": "data-sources"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next to each field in Values you can also pick a "
      },
      {
       "t": "bold",
       "v": "number format"
      },
      {
       "t": "text",
       "v": ", such as "
      },
      {
       "t": "italic",
       "v": "1,234"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "italic",
       "v": "12.34%"
      },
      {
       "t": "text",
       "v": ", or "
      },
      {
       "t": "bold",
       "v": "Own code…"
      },
      {
       "t": "text",
       "v": " to type one as in Excel. The table in Calc and the report shows the numbers that way, and keeps it when the data is refreshed. The Data Panel shows them as they are."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To change it later, pick it and click "
      },
      {
       "t": "bold",
       "v": "Edit pivot"
      },
      {
       "t": "text",
       "v": ", then "
      },
      {
       "t": "bold",
       "v": "Save pivot"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Ways to summarise"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next to each field in Values, pick how its numbers become one. Empty cells never count."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Sum"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Average"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Min"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Max"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Median"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Count"
       },
       {
        "t": "text",
        "v": ": how many cells are filled. "
       },
       {
        "t": "bold",
        "v": "Distinct count"
       },
       {
        "t": "text",
        "v": ": how many different values there are."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Standard deviation"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Variance"
       },
       {
        "t": "text",
        "v": ": how far the numbers spread around their average. They treat the rows as a sample, like STDEV.S and VAR.S in Excel, so one number alone gives an empty cell."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Product"
       },
       {
        "t": "text",
        "v": ": the numbers multiplied together."
       }
      ],
      [
       {
        "t": "bold",
        "v": "First"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "bold",
        "v": "Last"
       },
       {
        "t": "text",
        "v": ": the first and the last filled value, such as the closing balance of each month. They work for text and dates too."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "First"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "Last"
      },
      {
       "t": "text",
       "v": " go by the order of the rows in the source, from top to bottom, before the pivot table sorts anything. To use another order, such as by date, add a "
      },
      {
       "t": "bold",
       "v": "Sort"
      },
      {
       "t": "text",
       "v": " step to the source: rows with the same date keep the order they had. Where the source itself groups, pivots or removes duplicates, its rows are taken in the order of their columns, from left to right, unless a "
      },
      {
       "t": "bold",
       "v": "Sort"
      },
      {
       "t": "text",
       "v": " step comes after. A source made with the SQL Editor needs an "
      },
      {
       "t": "code",
       "v": "ORDER BY"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Total rows and the Total column are worked out from all their rows, not from the numbers shown. So the total of "
      },
      {
       "t": "bold",
       "v": "Last"
      },
      {
       "t": "text",
       "v": " is the last value of them all, and the total of a "
      },
      {
       "t": "bold",
       "v": "Standard deviation"
      },
      {
       "t": "text",
       "v": " is that of all the rows."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Show values as shares, differences, ranks or running totals"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next to each field in Values, the "
      },
      {
       "t": "bold",
       "v": "Show"
      },
      {
       "t": "text",
       "v": " list changes what its numbers say. The app works them out from the rows, so a share of an average is of the average of all the rows."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Share of grand total"
       },
       {
        "t": "text",
        "v": ": each number as a part of the total of everything, such as 12% of all deposits."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Share of row total"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Share of column total"
       },
       {
        "t": "text",
        "v": ": as a part of its row's total, or of its column's."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Share of parent total"
       },
       {
        "t": "text",
        "v": ": as a part of the group it is in, such as a branch's part of its region."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Difference from…"
       },
       {
        "t": "text",
        "v": ": pick a field in Rows or Columns and type an item, such as "
       },
       {
        "t": "italic",
        "v": "Month"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "italic",
        "v": "Jan"
       },
       {
        "t": "text",
        "v": ". Each number then shows how far it is from Jan's. "
       },
       {
        "t": "bold",
        "v": "% difference from…"
       },
       {
        "t": "text",
        "v": " shows it as a percentage. Jan itself, and rows where the field is added up, stay empty."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Rank, largest first"
       },
       {
        "t": "text",
        "v": " (or smallest first): each number's place among the rows of its group, 1 for the largest. The grand total has no place."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Running total in…"
       },
       {
        "t": "text",
        "v": ": pick a field in Rows or Columns, such as "
       },
       {
        "t": "italic",
        "v": "Month"
       },
       {
        "t": "text",
        "v": ". Each number then adds up everything from the first month to its own, in the order in which the table shows them. Rows where that field is added up, and the Total column when the field is in Columns, stay empty. It works for a "
       },
       {
        "t": "bold",
        "v": "Sum"
       },
       {
        "t": "text",
        "v": " and a "
       },
       {
        "t": "bold",
        "v": "Count"
       },
       {
        "t": "text",
        "v": ", as averages and the like don't add up."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Shares show as percentages unless you pick another format. To see the amount and its share side by side, put the field in Values twice and pick "
      },
      {
       "t": "bold",
       "v": "Share of grand total"
      },
      {
       "t": "text",
       "v": " for one of them. Its column is then called, for example, "
      },
      {
       "t": "italic",
       "v": "Sum of Amount as share of grand total"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Add fields of your own"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Under "
      },
      {
       "t": "bold",
       "v": "Calculated fields"
      },
      {
       "t": "text",
       "v": " you can add a field that the source doesn't have, such as a profit or a margin."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Type a name, such as "
       },
       {
        "t": "italic",
        "v": "Profit"
       },
       {
        "t": "text",
        "v": ", and a formula, such as "
       },
       {
        "t": "italic",
        "v": "Sales - Cost"
       },
       {
        "t": "text",
        "v": ". "
       },
       {
        "t": "bold",
        "v": "Put in a field…"
       },
       {
        "t": "text",
        "v": " writes a field's name for you."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Add"
       },
       {
        "t": "text",
        "v": ". The new field goes in Values, where you can pick its number format and how it is shown, like any other."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A column in a formula stands for its "
      },
      {
       "t": "bold",
       "v": "sum"
      },
      {
       "t": "text",
       "v": ", as in Excel. So "
      },
      {
       "t": "italic",
       "v": "Margin = (Sales - Cost) / Sales"
      },
      {
       "t": "text",
       "v": " is the whole profit by the whole sales in each row, and in each total too. It is never the sum or the average of the margins above it."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "A formula can use "
       },
       {
        "t": "code",
        "v": "+ - * /"
       },
       {
        "t": "text",
        "v": " and brackets, numbers, and ABS, ROUND, FLOOR, CEIL, COALESCE and IF, such as "
       },
       {
        "t": "italic",
        "v": "IF(Sales > 0, Cost / Sales, 0)"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "It can name another calculated field: "
       },
       {
        "t": "italic",
        "v": "Margin = Profit / Sales"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Names with spaces can stand as they are. Put a name with signs in it in square brackets, such as "
       },
       {
        "t": "italic",
        "v": "[Cost (BDT)]"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "An empty cell counts as 0 when another column of the formula has a number. Where you divide by 0, or nothing is there to add up, the cell stays empty."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Running total"
       },
       {
        "t": "text",
        "v": " works for a field that adds up, such as "
       },
       {
        "t": "italic",
        "v": "Sales - Cost"
       },
       {
        "t": "text",
        "v": ", and not for one such as a margin."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To change a formula, click "
      },
      {
       "t": "bold",
       "v": "✎"
      },
      {
       "t": "text",
       "v": " next to it, type the new one and click "
      },
      {
       "t": "bold",
       "v": "Add"
      },
      {
       "t": "text",
       "v": ". To work something out for each row first, such as price times quantity, add a calculated column to the source instead."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Group dates and numbers"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next to a date in Rows or Columns, pick how to put its dates together: "
      },
      {
       "t": "bold",
       "v": "Year"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Quarter"
      },
      {
       "t": "text",
       "v": " ("
      },
      {
       "t": "italic",
       "v": "2026 Q1"
      },
      {
       "t": "text",
       "v": "), "
      },
      {
       "t": "bold",
       "v": "Month"
      },
      {
       "t": "text",
       "v": " ("
      },
      {
       "t": "italic",
       "v": "Jan 2026"
      },
      {
       "t": "text",
       "v": "), "
      },
      {
       "t": "bold",
       "v": "Month, all years"
      },
      {
       "t": "text",
       "v": " ("
      },
      {
       "t": "italic",
       "v": "Jan"
      },
      {
       "t": "text",
       "v": ", with every January together), "
      },
      {
       "t": "bold",
       "v": "Week"
      },
      {
       "t": "text",
       "v": " (shown by its first day, a Sunday) or "
      },
      {
       "t": "bold",
       "v": "Day"
      },
      {
       "t": "text",
       "v": ". To compare the years month by month, put the date in Columns by "
      },
      {
       "t": "bold",
       "v": "Year"
      },
      {
       "t": "text",
       "v": ", and the same date in Rows by "
      },
      {
       "t": "bold",
       "v": "Month, all years"
      },
      {
       "t": "text",
       "v": ": add it once in each, and group the first before you add the second."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next to a number, pick "
      },
      {
       "t": "bold",
       "v": "In ranges of…"
      },
      {
       "t": "text",
       "v": " and type either:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "The size of each range, such as "
       },
       {
        "t": "italic",
        "v": "100000"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "italic",
        "v": "1 lakh"
       },
       {
        "t": "text",
        "v": ": the labels are then "
       },
       {
        "t": "italic",
        "v": "0 to 100,000"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "italic",
        "v": "100,000 to 200,000"
       },
       {
        "t": "text",
        "v": " and so on."
       }
      ],
      [
       {
        "t": "text",
        "v": "The numbers between the ranges, such as "
       },
       {
        "t": "italic",
        "v": "0, 100000, 500000"
       },
       {
        "t": "text",
        "v": ": the labels are then "
       },
       {
        "t": "italic",
        "v": "Below 0"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "italic",
        "v": "0 to 100,000"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "italic",
        "v": "100,000 to 500,000"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "italic",
        "v": "500,000 and above"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A number is in the range that starts with it, so 100,000 is in "
      },
      {
       "t": "italic",
       "v": "100,000 to 200,000"
      },
      {
       "t": "text",
       "v": ". Dates that are only text work when they are written as "
      },
      {
       "t": "italic",
       "v": "2026-01-31"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Put the labels in order"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Labels go by name, numbers by size and dates by time. Names of months, such as "
      },
      {
       "t": "italic",
       "v": "Jan"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "italic",
       "v": "January 2026"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "italic",
       "v": "জানুয়ারি"
      },
      {
       "t": "text",
       "v": ", go by the calendar when everything in the field is a month. A pivot table made before this version keeps its old order until you save it again with "
      },
      {
       "t": "bold",
       "v": "Edit pivot"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Next to a field in Rows or Columns, the list "
      },
      {
       "t": "bold",
       "v": "In order"
      },
      {
       "t": "text",
       "v": " changes that:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Last to first"
       },
       {
        "t": "text",
        "v": " turns the order round."
       }
      ],
      [
       {
        "t": "text",
        "v": "For a field in Rows, "
       },
       {
        "t": "bold",
        "v": "Sum of Amount, largest first"
       },
       {
        "t": "text",
        "v": " (or smallest first) puts the largest branch at the top. With two or more fields in Rows, each goes in order within its group. Every subtotal stays with its group, and the grand total stays last."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A running total follows the order that the table shows."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Keep only some labels"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Under "
      },
      {
       "t": "bold",
       "v": "Keep only"
      },
      {
       "t": "text",
       "v": ", pick a field and a test, type the number or text, and click "
      },
      {
       "t": "bold",
       "v": "Add"
      },
      {
       "t": "text",
       "v": ". You can add more than one; a label must pass them all."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Top"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "bottom"
       },
       {
        "t": "text",
        "v": ": such as the 10 branches with the largest "
       },
       {
        "t": "bold",
        "v": "Sum of Amount"
       },
       {
        "t": "text",
        "v": ". With a field before it in Rows, it is the top 10 of each group. Two with the same amount share a place, so you can get one more."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Where a value…"
       },
       {
        "t": "text",
        "v": ": such as the branches where "
       },
       {
        "t": "bold",
        "v": "Sum of Amount"
       },
       {
        "t": "text",
        "v": " is more than 1,000,000. A group with nothing left goes too."
       }
      ],
      [
       {
        "t": "bold",
        "v": "By its label…"
       },
       {
        "t": "text",
        "v": ": such as the branches whose name begins with "
       },
       {
        "t": "italic",
        "v": "Dh"
       },
       {
        "t": "text",
        "v": ", or the dates from "
       },
       {
        "t": "italic",
        "v": "2026-01-01"
       },
       {
        "t": "text",
        "v": ". It works for every column of the source, also one that isn't in the table."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Top"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "bottom"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "where a value"
      },
      {
       "t": "text",
       "v": " leave labels out after everything is added up. So the totals, and the shares of a total, still count what you no longer see. Say so in the report, so that readers don't look for a mistake. "
      },
      {
       "t": "bold",
       "v": "By its label"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "bold",
       "v": "Filters"
      },
      {
       "t": "text",
       "v": " leave rows out before, so the totals don't count them."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Close and open groups"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A closed group shows only its subtotal. On the page, right-click a row of the pivot table and pick "
      },
      {
       "t": "bold",
       "v": "Close group"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Open group"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Close all groups"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "bold",
       "v": "Open all groups"
      },
      {
       "t": "text",
       "v": ". The table needs two or more fields in Rows, and "
      },
      {
       "t": "bold",
       "v": "Subtotals and grand total"
      },
      {
       "t": "text",
       "v": ". The PDF and the Word copy show the groups as they are on the page, and "
      },
      {
       "t": "bold",
       "v": "Undo"
      },
      {
       "t": "text",
       "v": " brings them back."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The layout and closed groups change only what the report shows. The table in Calc keeps every row and every label, so formulas and charts that read it stay right."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "See the rows behind a figure"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Double-click a figure of the pivot table, on the page or in Tables & Calc, to see the rows that it was worked out from. On the page you can also right-click it and pick "
      },
      {
       "t": "bold",
       "v": "Show the rows behind this figure"
      },
      {
       "t": "text",
       "v": ". It works for subtotals, totals and the "
      },
      {
       "t": "bold",
       "v": "Total"
      },
      {
       "t": "text",
       "v": " column too."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The window shows what the figure is and what the rows come to. You can only look at the rows there. They come 100 at a time, and the figure counts all of them."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "When the figure is shown as a share, a difference, a rank or a running total, the rows are those of the plain value behind it, and the window says so."
       }
      ],
      [
       {
        "t": "text",
        "v": "When it adds up a linked table, you see that table's rows, such as the loans of a branch. "
       },
       {
        "t": "bold",
        "v": "Rows of"
       },
       {
        "t": "text",
        "v": " changes to the other table."
       }
      ],
      [
       {
        "t": "text",
        "v": "When the data changed after the last refresh, the window says what the report still shows."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To type over a cell of a pivot table, press "
      },
      {
       "t": "code",
       "v": "F2"
      },
      {
       "t": "text",
       "v": " in Tables & Calc, or "
      },
      {
       "t": "code",
       "v": "F2"
      },
      {
       "t": "text",
       "v": " or a letter on the page. A refresh puts the pivot table's own figure back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "A pivot chart"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In the builder, click "
      },
      {
       "t": "bold",
       "v": "Create pivot chart"
      },
      {
       "t": "text",
       "v": " instead of "
      },
      {
       "t": "bold",
       "v": "Create pivot table"
      },
      {
       "t": "text",
       "v": " to make the pivot table and open the chart maker on it straight away. In the "
      },
      {
       "t": "bold",
       "v": "Charts"
      },
      {
       "t": "text",
       "v": " panel, "
      },
      {
       "t": "bold",
       "v": "+ Pivot chart"
      },
      {
       "t": "text",
       "v": " starts the same way."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Two tables that belong together"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If one source has the details (such as loans by branch) and another has more about each branch (such as its region), you can link them once on the "
      },
      {
       "t": "bold",
       "v": "Combine"
      },
      {
       "t": "text",
       "v": " tab with "
      },
      {
       "t": "bold",
       "v": "Relationships"
      },
      {
       "t": "text",
       "v": ". After that, pivot tables can use columns from both, and the "
      },
      {
       "t": "bold",
       "v": "Columns from a linked table"
      },
      {
       "t": "text",
       "v": " step brings them in."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Further away:"
       },
       {
        "t": "text",
        "v": " if Loans is linked to Branches, and Branches to Regions, a pivot table on Loans can use the columns of Regions too. When there are two ways to a table, each column says which way it goes, such as "
       },
       {
        "t": "bold",
        "v": "Region via Seller"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Targets and other figures that are there once for each branch:"
       },
       {
        "t": "text",
        "v": " make the pivot table on the table of branches, not on the loans. Its "
       },
       {
        "t": "bold",
        "v": "Values"
       },
       {
        "t": "text",
        "v": " can use the amounts of the loans, which are added up for each branch first, so targets and amounts are both right in every total. These columns go in "
       },
       {
        "t": "bold",
        "v": "Values"
       },
       {
        "t": "text",
        "v": " only."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Charts:"
       },
       {
        "t": "text",
        "v": " "
       },
       {
        "t": "bold",
        "v": "+ Chart"
       },
       {
        "t": "text",
        "v": " lists the columns of linked tables under the table's own. Saving such a chart makes a Data view with those columns, which the chart reads."
       }
      ]
     ]
    }
   ]
  },
  "export-pdf": {
   "title": "Export or print a report",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The PDF is the finished copy of your report: the one you print, email or file. DocuGrid's PDFs meet two standards: "
      },
      {
       "t": "bold",
       "v": "PDF/A"
      },
      {
       "t": "text",
       "v": ", made for keeping documents for many years, and "
      },
      {
       "t": "bold",
       "v": "PDF/UA"
      },
      {
       "t": "text",
       "v": ", so that screen readers can read them."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The quick way"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "Quick Export PDF"
      },
      {
       "t": "text",
       "v": " at the top right. DocuGrid opens the "
      },
      {
       "t": "bold",
       "v": "Publish"
      },
      {
       "t": "text",
       "v": " panel, checks the report and asks where to save the PDF. It uses the settings below as they are."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The Publish panel"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "Publish"
      },
      {
       "t": "text",
       "v": " in the strip on the left (the shield with a tick). The "
      },
      {
       "t": "bold",
       "v": "Export PDF"
      },
      {
       "t": "text",
       "v": " tab shows your settings on the left and the first pages of the report on the right."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The Publish panel: the export settings on the left and the report's pages on the right",
     "src": "img/publish.jpg"
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Pick what to export"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "What to export"
      },
      {
       "t": "text",
       "v": " is there when the file has several documents or a Calc table. It starts at "
      },
      {
       "t": "bold",
       "v": "The open document"
      },
      {
       "t": "text",
       "v": ". You can also pick a group of documents, as in "
      },
      {
       "t": "link",
       "v": "Keep several documents in one file",
       "to": "several-documents"
      },
      {
       "t": "text",
       "v": ", or a copy for each row of a table, as in "
      },
      {
       "t": "link",
       "v": "Make a letter for each row of a table",
       "to": "mail-merge"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "1. Pick a preset"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Print / board pack (300 DPI):"
       },
       {
        "t": "text",
        "v": " sharp pictures for printing. The file is bigger."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Digital / email (150 DPI):"
       },
       {
        "t": "text",
        "v": " a smaller file for email and screens."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Print shop:"
       },
       {
        "t": "text",
        "v": " adds bleed and crop marks. See "
       },
       {
        "t": "link",
        "v": "Set up and design the page",
        "to": "page-setup"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "2. Check \"Before export\""
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "This box lists anything that would make the PDF wrong, such as a value or chart whose table was deleted. Each line says what is wrong. Click "
      },
      {
       "t": "bold",
       "v": "Go to the document"
      },
      {
       "t": "text",
       "v": " to fix them."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "When it says "
      },
      {
       "t": "bold",
       "v": "✓ Every value, table, chart and picture resolves."
      },
      {
       "t": "text",
       "v": ", you are ready."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid will not export a report that still has problems on this list. This stops a PDF with missing numbers from going out by mistake."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The top bar also shows "
      },
      {
       "t": "bold",
       "v": "to fix before export"
      },
      {
       "t": "text",
       "v": " with a count, in every panel, while there are problems."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "3. Sign-back corner marks"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Add sign-back corner marks"
      },
      {
       "t": "text",
       "v": " puts four tiny squares near the corners of each page. If the PDF will be printed, signed by hand and scanned back, they let DocuGrid line the scan up with the PDF and check that nothing else was written on it. Leave it ticked unless you have a reason not to."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "4. PDF layers"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Put content on PDF layers"
      },
      {
       "t": "text",
       "v": " lets readers switch the text, tables, charts, pictures, and headers and footers on or off in Acrobat or Foxit. Untick a layer below it to have it start switched off. The pages on the right show what readers will see. Click "
      },
      {
       "t": "bold",
       "v": "Redraw"
      },
      {
       "t": "text",
       "v": " if you want to draw them again."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "5. Tracked changes"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "This box is there only while the report has changes to accept or reject. Unless you tick "
      },
      {
       "t": "bold",
       "v": "Show them in the PDF"
      },
      {
       "t": "text",
       "v": ", the PDF has the final text. See "
      },
      {
       "t": "link",
       "v": "Comments and track changes",
       "to": "reviewing"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "6. Export"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Export PDF…"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick a folder and a name, and click "
       },
       {
        "t": "bold",
        "v": "Save"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Under the button, DocuGrid says "
       },
       {
        "t": "bold",
        "v": "Saved"
       },
       {
        "t": "text",
        "v": " with the file name and the number of pages."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If DocuGrid has anything to tell you about the PDF, it is listed under that line."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Print from DocuGrid"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "File"
       },
       {
        "t": "text",
        "v": ", then "
       },
       {
        "t": "bold",
        "v": "Print…"
       },
       {
        "t": "text",
        "v": ", or click "
       },
       {
        "t": "bold",
        "v": "Print…"
       },
       {
        "t": "text",
        "v": " in the Publish panel."
       }
      ],
      [
       {
        "t": "text",
        "v": "Windows' own print window opens. Pick the printer, the pages and the number of copies, and click "
       },
       {
        "t": "bold",
        "v": "Print"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The paper has the pages of the PDF, with all its layers. A page larger than the paper is made smaller to fit. You can go on working while it prints."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If the page will be signed and checked later, export the PDF too, with the same settings: the Sign-Back Studio compares the paper with the PDF."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Headings in the right order"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "PDF/UA is the standard that lets screen readers read the PDF, and DocuGrid will not break it. Its most common rule is about headings: the first heading must be Heading 1, and a heading may not skip a level (a Heading 3 straight after a Heading 1). If a heading breaks the rule, "
      },
      {
       "t": "bold",
       "v": "Before export"
      },
      {
       "t": "text",
       "v": " names it and says which heading level to use instead."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Other messages are explained in "
      },
      {
       "t": "link",
       "v": "Common problems and what the messages mean",
       "to": "problems"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "mail-merge": {
   "title": "Make a letter for each row of a table",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A "
      },
      {
       "t": "bold",
       "v": "mail merge"
      },
      {
       "t": "text",
       "v": " makes a copy of the open document for each row of a table, each filled with that row's values: a letter to each branch, or a statement for each customer. You write the document once."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "1. Make the table"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In "
      },
      {
       "t": "bold",
       "v": "Tables & Calc"
      },
      {
       "t": "text",
       "v": ", make a table with a row for each copy and a column for each thing that changes, such as "
      },
      {
       "t": "italic",
       "v": "Branch"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "italic",
       "v": "Manager"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "italic",
       "v": "Limit"
      },
      {
       "t": "text",
       "v": ". See "
      },
      {
       "t": "link",
       "v": "Make tables and put them in the report",
       "to": "calc-tables"
      },
      {
       "t": "text",
       "v": ". A table filled from the Data Panel works too."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Empty rows are left out. One mail merge makes 500 copies at most."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "2. Turn the columns into settings"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "File"
       },
       {
        "t": "text",
        "v": ", then "
       },
       {
        "t": "bold",
        "v": "Mail merge…"
       },
       {
        "t": "text",
        "v": ". "
       },
       {
        "t": "bold",
        "v": "Publish"
       },
       {
        "t": "text",
        "v": " opens with "
       },
       {
        "t": "bold",
        "v": "A copy for each row of a table"
       },
       {
        "t": "text",
        "v": " chosen."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pick the table."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Add them as settings"
       },
       {
        "t": "text",
        "v": ". Each column becomes a setting of the document, holding the first row's value for now."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A setting's name has only letters, digits, spaces, "
      },
      {
       "t": "code",
       "v": "_"
      },
      {
       "t": "text",
       "v": " and full stops, so a column called "
      },
      {
       "t": "italic",
       "v": "Limit (Tk)"
      },
      {
       "t": "text",
       "v": " becomes "
      },
      {
       "t": "italic",
       "v": "Limit Tk"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "3. Put them in the text"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Go back to the document. Where a value should go, type "
      },
      {
       "t": "code",
       "v": "="
      },
      {
       "t": "text",
       "v": " and pick it under "
      },
      {
       "t": "bold",
       "v": "Settings"
      },
      {
       "t": "text",
       "v": ", such as "
      },
      {
       "t": "code",
       "v": "Settings[Branch]"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Tables and charts can change with each copy as well. In the Data Panel, filter a view by the setting, as in "
      },
      {
       "t": "link",
       "v": "Keep several documents in one file",
       "to": "several-documents"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "4. Look, then export"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Go to "
       },
       {
        "t": "bold",
        "v": "Publish"
       },
       {
        "t": "text",
        "v": " again. Pick a row under "
       },
       {
        "t": "bold",
        "v": "Show the copy for"
       },
       {
        "t": "text",
        "v": ", and its pages show on the right."
       }
      ],
      [
       {
        "t": "text",
        "v": "Under "
       },
       {
        "t": "bold",
        "v": "Files"
       },
       {
        "t": "text",
        "v": ", pick "
       },
       {
        "t": "bold",
        "v": "A file for each row"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "One file with all the copies"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Under "
       },
       {
        "t": "bold",
        "v": "Name each by its"
       },
       {
        "t": "text",
        "v": ", pick the column that names the files."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Export PDF…"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Export Word copy (.docx)…"
       },
       {
        "t": "text",
        "v": ", and choose a folder and a name."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "With the name "
      },
      {
       "t": "italic",
       "v": "Letter"
      },
      {
       "t": "text",
       "v": ", the files are called "
      },
      {
       "t": "italic",
       "v": "Letter - Dhaka.pdf"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "italic",
       "v": "Letter - Khulna.pdf"
      },
      {
       "t": "text",
       "v": " and so on. A file that is there already is never replaced: the new one gets a number after its name."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "In one file, each copy starts at page 1 and has its own bookmark. "
      },
      {
       "t": "bold",
       "v": "Print…"
      },
      {
       "t": "text",
       "v": " sends all the copies to the printer as one job."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Your document stays as it was: only the copies have the other rows' values."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "If it stops"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid checks every row before it asks where to save. A line such as "
      },
      {
       "t": "bold",
       "v": "Khulna: Due is empty, and its setting holds a date"
      },
      {
       "t": "text",
       "v": " names the row and the column. Put the value in the table, or change the setting's kind to "
      },
      {
       "t": "bold",
       "v": "Text"
      },
      {
       "t": "text",
       "v": " in "
      },
      {
       "t": "bold",
       "v": "File"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "bold",
       "v": "Document settings…"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Numbers that Calc shows with commas or a currency sign are kept as text, so the letter shows them the same way. If a view compares such a number with a column, change the setting's kind to "
      },
      {
       "t": "bold",
       "v": "Number"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "sign-back": {
   "title": "Check signed paper copies",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Some reports are printed, signed by hand and scanned back. The "
      },
      {
       "t": "bold",
       "v": "Smart Sign-Back Studio"
      },
      {
       "t": "text",
       "v": " puts the signatures from the scan onto the original PDF, and warns you if anything else on the paper changed, such as a number written over by hand."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "It works best with PDFs exported with "
      },
      {
       "t": "bold",
       "v": "Add sign-back corner marks"
      },
      {
       "t": "text",
       "v": " ticked (see "
      },
      {
       "t": "link",
       "v": "Export or print a report",
       "to": "export-pdf"
      },
      {
       "t": "text",
       "v": "). The four tiny corner squares let DocuGrid line the scan up with the PDF exactly."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A PDF without them works too, also one that another program made, such as a letter saved from Word. DocuGrid then lines the scan up by what is printed on the page. That is a "
      },
      {
       "t": "bold",
       "v": "weaker check"
      },
      {
       "t": "text",
       "v": ": compare the ink with the paper yourself before you save."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "1. Load and line up"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Open "
       },
       {
        "t": "bold",
        "v": "Publish"
       },
       {
        "t": "text",
        "v": " and click the "
       },
       {
        "t": "bold",
        "v": "Smart Sign-Back Studio"
       },
       {
        "t": "text",
        "v": " tab."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Open PDF…"
       },
       {
        "t": "text",
        "v": " and pick the PDF that was printed, exactly as it was. If it was signed back before, see "
       },
       {
        "t": "bold",
        "v": "More signatures later"
       },
       {
        "t": "text",
        "v": " below."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Add scan or photo…"
       },
       {
        "t": "text",
        "v": " and pick the scan of a signed page. A phone photo works too."
       }
      ],
      [
       {
        "t": "text",
        "v": "DocuGrid finds which page it is, straightens it, and lists it with what it found. Leave "
       },
       {
        "t": "bold",
        "v": "Page of the scan"
       },
       {
        "t": "text",
        "v": " on "
       },
       {
        "t": "bold",
        "v": "Find the page for me"
       },
       {
        "t": "text",
        "v": " unless it picks the wrong page."
       }
      ],
      [
       {
        "t": "text",
        "v": "Add a scan for each signed page."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If a scan can't be lined up, DocuGrid says why, and may offer buttons under the message:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Page 3"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Page 4"
       },
       {
        "t": "text",
        "v": " and so on: these pages look the same, such as an empty form that is in the PDF twice. Click the one that was signed."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Line up by its print"
       },
       {
        "t": "text",
        "v": ": the corner marks weren't found, for example because the scanner cut the corners off. This gives the weaker check."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Line it up by hand"
       },
       {
        "t": "text",
        "v": ": DocuGrid couldn't line the scan up by itself. See below."
       }
      ]
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "Line a scan up by hand"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "When a scan is refused, you can show DocuGrid a few places that are on both the page and the scan."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "If the PDF has more than one page, pick the page under "
       },
       {
        "t": "bold",
        "v": "Page of the scan"
       },
       {
        "t": "text",
        "v": " first."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Line it up by hand"
       },
       {
        "t": "text",
        "v": ". The page and the scan appear side by side."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click a sharp corner of the print on the page, such as the start of a line or the corner of a table. Then click the same place on the scan. A numbered dot marks each one."
       }
      ],
      [
       {
        "t": "text",
        "v": "Do this for 3 places, or 4 for a phone photo. Spread them over the page, near its corners, not in a row."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Line up with these spots"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A click on the page again moves the dot that waits for its place on the scan; a click on the scan again moves the last dot there. "
      },
      {
       "t": "bold",
       "v": "Clear spots"
      },
      {
       "t": "text",
       "v": " starts over."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid then lines the scan up from your spots and checks them against the print. If they don't agree, it says which spot is off, and you can pick it again. Nothing is taken on your spots alone, and it is still the weaker check."
      }
     ]
    },
    {
     "t": "img",
     "alt": "The Sign-Back Studio with a signed page lined up and its ink shown",
     "src": "img/sign-back.jpg"
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "2. Look and clean up"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Page with ink"
       },
       {
        "t": "text",
        "v": " shows the original page with the ink from the scan on top. "
       },
       {
        "t": "bold",
        "v": "Straightened scan"
       },
       {
        "t": "text",
        "v": " shows the scan itself."
       }
      ],
      [
       {
        "t": "text",
        "v": "Each scan is listed with "
       },
       {
        "t": "bold",
        "v": "no warnings"
       },
       {
        "t": "text",
        "v": ", or with what DocuGrid noticed, such as a page that was "
       },
       {
        "t": "bold",
        "v": "upside down"
       },
       {
        "t": "text",
        "v": " (it turns it round for you) or marks over the printed text."
       }
      ],
      [
       {
        "t": "bold",
        "v": "weaker check"
       },
       {
        "t": "text",
        "v": " beside a scan means that it was lined up by its print. Look at "
       },
       {
        "t": "bold",
        "v": "Page with ink"
       },
       {
        "t": "text",
        "v": " and check that the signature sits where it is on the paper."
       }
      ],
      [
       {
        "t": "bold",
        "v": "A warning over the printed text can mean the paper was changed after printing."
       },
       {
        "t": "text",
        "v": " Look at it closely before you go on."
       }
      ],
      [
       {
        "t": "text",
        "v": "The "
       },
       {
        "t": "bold",
        "v": "Clean-up brush"
       },
       {
        "t": "text",
        "v": " removes dust and specks from the ink. Pick a "
       },
       {
        "t": "bold",
        "v": "Size"
       },
       {
        "t": "text",
        "v": ", then brush over the specks. "
       },
       {
        "t": "bold",
        "v": "Undo stroke"
       },
       {
        "t": "text",
        "v": " takes the last one back. The warnings stay as they were found."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Stop and go on later"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid keeps the review on your PC after every change: the scans, the ink and your brush strokes. You can close DocuGrid, or open another PDF, and nothing is lost."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "To go on, open the "
       },
       {
        "t": "bold",
        "v": "Smart Sign-Back Studio"
       },
       {
        "t": "text",
        "v": " and click "
       },
       {
        "t": "bold",
        "v": "Go on"
       },
       {
        "t": "text",
        "v": " beside the PDF under "
       },
       {
        "t": "bold",
        "v": "Reviews kept on this PC"
       },
       {
        "t": "text",
        "v": ". Tick again that you have looked at the warnings before you save."
       }
      ],
      [
       {
        "t": "text",
        "v": "If the PDF was moved or renamed since, click "
       },
       {
        "t": "bold",
        "v": "Open PDF…"
       },
       {
        "t": "text",
        "v": " and pick it where it is now. The review comes back with it."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Delete"
       },
       {
        "t": "text",
        "v": ", clicked twice, removes a review. To remove the one that is open, take away its scans with "
       },
       {
        "t": "bold",
        "v": "✕"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "A kept review holds small pictures of the signed pages. They are in DocuGrid's own folder in your Windows account, not encrypted, and never in your report or its file. Delete a review when you no longer need it. DocuGrid keeps the last 20."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "3. Save and seal"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Tick what the studio asks about, if it asks anything."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Save signed PDF…"
       },
       {
        "t": "text",
        "v": " and pick a name."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The studio may ask for up to three ticks:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "I have looked at the warnings on these pages"
       },
       {
        "t": "text",
        "v": ", when there are warnings."
       }
      ],
      [
       {
        "t": "bold",
        "v": "I have compared the ink with the paper"
       },
       {
        "t": "text",
        "v": ", when a scan got the weaker check."
       }
      ],
      [
       {
        "t": "bold",
        "v": "PDF readers may say that this PDF was changed after its digital signature"
       },
       {
        "t": "text",
        "v": ", when the PDF has one. Adding ink always changes the file, so sign on paper first and put the digital signature on last."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The ink goes on its own locked layer in a copy of the PDF; the original pages stay exactly as they were. DocuGrid also writes a record (a SHA-256 fingerprint) into the copy."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Before it saves, DocuGrid draws the signed pages and checks that the ink is where it was put and that nothing else changed. If not, it makes no signed PDF and says why."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "PDFs that can't be signed back"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Encrypted PDFs"
       },
       {
        "t": "text",
        "v": ", with or without a password to open them."
       }
      ],
      [
       {
        "t": "text",
        "v": "PDFs that are put together in a way that would move the ink, or that can't be read in full. This is rare."
       }
      ],
      [
       {
        "t": "text",
        "v": "Pages with too little print to line a scan up with, when they have no corner marks. Lining up by hand doesn't help there either: the print has to agree with the spots."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "For the first two, print or save the PDF as a new PDF in the program it came from, and open that one. The same scans fit it."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "More signatures later"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A report that several people sign one after another goes through several rounds. Each round adds its ink to the PDF of the round before."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "After you save the signed PDF, click "
       },
       {
        "t": "bold",
        "v": "Start the next round"
       },
       {
        "t": "text",
        "v": ". On another day, click "
       },
       {
        "t": "bold",
        "v": "Open PDF…"
       },
       {
        "t": "text",
        "v": " and pick the signed PDF."
       }
      ],
      [
       {
        "t": "text",
        "v": "The studio shows which round it is and which pages are signed already."
       }
      ],
      [
       {
        "t": "text",
        "v": "Add the scans of what was signed since, look at them and save as before. DocuGrid suggests a name such as "
       },
       {
        "t": "code",
        "v": "board-signed-2.pdf"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "Only the new ink is taken from a scan. It doesn't matter whether people sign the same sheet of paper, a print of the signed PDF, or a copy that was printed before the others signed. For such an older copy, the studio says that the earlier signatures aren't on it."
       }
      ],
      [
       {
        "t": "text",
        "v": "One page takes one scan in each round. If two people signed two copies of the same page, save after the first and add the second in the next round."
       }
      ],
      [
       {
        "t": "text",
        "v": "Use the signed PDF exactly as DocuGrid saved it. If another program saved it again, or added a digital signature or comments, it can't take another round. Put a digital signature on last."
       }
      ],
      [
       {
        "t": "text",
        "v": "Every round has its own locked layer, and a PDF can have up to 20."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Check a signed PDF later"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click "
      },
      {
       "t": "bold",
       "v": "Check a signed PDF…"
      },
      {
       "t": "text",
       "v": " and pick the file. DocuGrid says whether "
      },
      {
       "t": "bold",
       "v": "the sign-back record checks out"
      },
      {
       "t": "text",
       "v": ", for every round, and lists what was signed in each."
      }
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "The record shows changes made by mistake, such as a file that was damaged or edited. It is not a digital signature: someone who wants to cheat could rebuild it. For legal signing, use your organisation's digital signature tools."
      }
     ]
    }
   ]
  },
  "agents": {
   "title": "Let an AI agent use DocuGrid",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "An AI agent, such as Claude Desktop, can make and change DocuGrid reports for you: write text, build tables from data, make charts and export PDFs. It does this through "
      },
      {
       "t": "bold",
       "v": "dgd.exe"
      },
      {
       "t": "text",
       "v": ", a small program in the DocuGrid folder, using the same commands as the app's buttons."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "This is optional. You do not need it to use DocuGrid."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "What an agent can and cannot do"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "It works "
       },
       {
        "t": "bold",
        "v": "only in the folders you give it"
       },
       {
        "t": "text",
        "v": ". You decide, folder by folder, whether it may only open files there, also save reports there, or also save PDF and Word exports there."
       }
      ],
      [
       {
        "t": "bold",
        "v": "It can't guess a name."
       },
       {
        "t": "text",
        "v": " If it asks for a table, column, sheet, chart or font that isn't there, nothing changes and it gets the list of those that are."
       }
      ],
      [
       {
        "t": "bold",
        "v": "It can look before it reads."
       },
       {
        "t": "text",
        "v": " One command, "
       },
       {
        "t": "code",
        "v": "outline"
       },
       {
        "t": "text",
        "v": ", gives it a short list of the headings, tables, columns and charts, so even a small AI model on your own PC can find its way in a long report."
       }
      ],
      [
       {
        "t": "bold",
        "v": "It can say first what a command would do"
       },
       {
        "t": "text",
        "v": ", in plain words, without doing it. Ask it to \"try out\" a change."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Each change can be undone"
       },
       {
        "t": "text",
        "v": " in one step while it works on the report. Once it has saved, go back with "
       },
       {
        "t": "link",
        "v": "Version history",
        "to": "files"
       },
       {
        "t": "text",
        "v": " if versions were kept."
       }
      ],
      [
       {
        "t": "text",
        "v": "Some things stay "
       },
       {
        "t": "bold",
        "v": "for people only"
       },
       {
        "t": "text",
        "v": ": passphrases and keyfiles, allowing linked files and SQL views, clearing the SQL history and change log, and opening links. An agent that asks is refused."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Everything it does is recorded in the report."
       },
       {
        "t": "text",
        "v": " Open the report in DocuGrid and click the lock at the bottom of the left strip: the security list says "
       },
       {
        "t": "bold",
        "v": "An agent used dgd on this file"
       },
       {
        "t": "text",
        "v": ", with how many commands and when."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Set it up in Claude Desktop"
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Make a folder for the agent's work, for example "
       },
       {
        "t": "code",
        "v": "C:\\Reports\\Agent"
       },
       {
        "t": "text",
        "v": ", and one for its exports, for example "
       },
       {
        "t": "code",
        "v": "C:\\Reports\\Out"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "In Claude Desktop, open its settings for MCP servers. Its settings file is "
       },
       {
        "t": "code",
        "v": "%APPDATA%\\Claude\\claude_desktop_config.json"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "text",
        "v": "Add DocuGrid, with your folder for DocuGrid and your two folders:"
       }
      ]
     ]
    },
    {
     "t": "pre",
     "v": "{\n  \"mcpServers\": {\n    \"docugrid\": {\n      \"command\": \"C:\\\\DocuGrid\\\\dgd.exe\",\n      \"args\": [\"mcp\", \"--edit\", \"C:\\\\Reports\\\\Agent\",\n               \"--export\", \"C:\\\\Reports\\\\Out\"]\n    }\n  }\n}"
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Restart Claude Desktop and ask it, for example, to \"make a one-page DocuGrid report about this month's deposits and export it as a PDF\"."
       }
      ],
      [
       {
        "t": "text",
        "v": "Open the report it saved in DocuGrid to check it before you use it."
       }
      ]
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "code",
        "v": "--read"
       },
       {
        "t": "text",
        "v": " lets the agent open files in a folder but not save there."
       }
      ],
      [
       {
        "t": "code",
        "v": "--edit"
       },
       {
        "t": "text",
        "v": " also lets it save reports there."
       }
      ],
      [
       {
        "t": "code",
        "v": "--export"
       },
       {
        "t": "text",
        "v": " also lets it save PDF and Word exports there."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Write each folder path with two backslashes, as above."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "If your AI app takes only so many tools"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid offers each of its commands as a tool, well over 100. Some AI apps refuse that many, or warn that there are too many. Add "
      },
      {
       "t": "code",
       "v": "\"--tools\", \"few\""
      },
      {
       "t": "text",
       "v": " to the list after "
      },
      {
       "t": "code",
       "v": "\"mcp\""
      },
      {
       "t": "text",
       "v": ":"
      }
     ]
    },
    {
     "t": "pre",
     "v": "\"args\": [\"mcp\", \"--tools\", \"few\",\n         \"--edit\", \"C:\\\\Reports\\\\Agent\",\n         \"--export\", \"C:\\\\Reports\\\\Out\"]"
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The app then sees 38 tools: the commands used most, and two that find and run all the others. The agent can still do everything, with the same limits, but it may need a step more for the rarer things. Leave the option out if your app has no such limit."
      }
     ]
    },
    {
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "For a small AI model on your PC"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A small model, of about 4 billion parameters, reads little at a time. Use "
      },
      {
       "t": "code",
       "v": "\"--tools\", \"small\""
      },
      {
       "t": "text",
       "v": " in place of "
      },
      {
       "t": "code",
       "v": "\"few\""
      },
      {
       "t": "text",
       "v": ". It then sees 15 tools: "
      },
      {
       "t": "code",
       "v": "outline"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "open_document"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "add_text"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "insert"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "set_text_kind"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "format_text"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "replace"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "undo"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "calc_set_cell"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "add_pivot"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "refresh_all"
      },
      {
       "t": "text",
       "v": ", "
      },
      {
       "t": "code",
       "v": "save"
      },
      {
       "t": "text",
       "v": " and "
      },
      {
       "t": "code",
       "v": "export_pdf"
      },
      {
       "t": "text",
       "v": ", and the two that find and run the others. Each has a one-line description with an example, and takes only plain values: words, numbers, yes or no, or a list of them. All of it, with the instructions, is about 15 KB, where "
      },
      {
       "t": "code",
       "v": "few"
      },
      {
       "t": "text",
       "v": " is about 115 KB. The other commands, and the other fields of these, still work through "
      },
      {
       "t": "code",
       "v": "run_command"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "How an agent finds its way in a report"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "This part is for whoever writes a script or sets up a small AI model. "
      },
      {
       "t": "code",
       "v": "outline"
      },
      {
       "t": "text",
       "v": " changes nothing and answers in one short piece, however long the report is:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"outline\"}"
       },
       {
        "t": "text",
        "v": " gives the open document's sections, headings and figures, and the file's tables, with each column's type and a few of its values, its named cells, charts and Data views. If the file has more documents, it names those too."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"outline\",\"part\":\"ID\"}"
       },
       {
        "t": "text",
        "v": ", with the ID of a heading or section, lists each paragraph, table and picture in it by its first words."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"outline\",\"table\":\"Loans\"}"
       },
       {
        "t": "text",
        "v": " gives all the columns of one table."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"outline\",\"document\":\"ID\"}"
       },
       {
        "t": "text",
        "v": " looks at another document of the file without opening it."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The names and IDs in the answer are the ones that all other commands take. If there is more than fits, "
      },
      {
       "t": "code",
       "v": "left_out"
      },
      {
       "t": "text",
       "v": " says how much, and how to ask for it. A live value shows as what it reads, such as "
      },
      {
       "t": "code",
       "v": "{Loans[Amount]}"
      },
      {
       "t": "text",
       "v": ", so that nobody copies its number by hand."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Put such lines in a file and give it to "
      },
      {
       "t": "code",
       "v": "dgd run"
      },
      {
       "t": "text",
       "v": ", or use the same names as tools with "
      },
      {
       "t": "code",
       "v": "dgd mcp"
      },
      {
       "t": "text",
       "v": ". "
      },
      {
       "t": "code",
       "v": "dgd reference"
      },
      {
       "t": "text",
       "v": " prints a page with every command: what it does, its fields and an example. "
      },
      {
       "t": "code",
       "v": "dgd schema"
      },
      {
       "t": "text",
       "v": " gives the same for a program to read."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "How an agent writes and formats text"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "These commands do what the buttons on the "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab do, and the buttons use them too. A place is always an ID from the outline, never a number of lines or letters:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"add_text\",\"under\":\"ID\",\"kind\":\"heading_2\",\"text\":\"Results\"}"
       },
       {
        "t": "text",
        "v": " puts a heading at the end of the part under a heading. With "
       },
       {
        "t": "code",
        "v": "after"
       },
       {
        "t": "text",
        "v": " it comes right after a block. "
       },
       {
        "t": "code",
        "v": "kind"
       },
       {
        "t": "text",
        "v": " can be "
       },
       {
        "t": "code",
        "v": "paragraph"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "callout"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "quote"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "heading_1"
       },
       {
        "t": "text",
        "v": " to "
       },
       {
        "t": "code",
        "v": "heading_6"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "bullets"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "numbers"
       },
       {
        "t": "text",
        "v": "; each line of a list's text is an item."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"set_text_kind\",\"blocks\":[\"ID\"],\"kind\":\"bullets\"}"
       },
       {
        "t": "text",
        "v": " makes text that is there a heading, a list or a paragraph."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"format_text\",\"blocks\":[\"ID\"],\"words\":\"net profit\",\"bold\":true}"
       },
       {
        "t": "text",
        "v": " changes how those words look; without "
       },
       {
        "t": "code",
        "v": "words"
       },
       {
        "t": "text",
        "v": ", all of the block."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"format_paragraphs\",\"blocks\":[\"ID\"],\"align\":\"justify\",\"space_after_pt\":6}"
       },
       {
        "t": "text",
        "v": " sets the alignment, spacing, indents, text direction or a style of your own."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"add_image\",\"data_base64\":\"...\"}"
       },
       {
        "t": "text",
        "v": " brings a picture into the file. One with more in it than the page can show is made smaller, and "
       },
       {
        "t": "code",
        "v": "note"
       },
       {
        "t": "text",
        "v": " says so. "
       },
       {
        "t": "code",
        "v": "{\"cmd\":\"set_full_pictures\",\"on\":true}"
       },
       {
        "t": "text",
        "v": " keeps those added after it in full, and "
       },
       {
        "t": "code",
        "v": "as_shapes"
       },
       {
        "t": "text",
        "v": " redraws a simple logo as shapes."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"insert\",\"kind\":\"table\",\"table\":\"Loans\",\"after\":\"ID\",\"caption\":\"Loans by branch\"}"
       },
       {
        "t": "text",
        "v": " does what the "
       },
       {
        "t": "bold",
        "v": "Insert"
       },
       {
        "t": "text",
        "v": " tab does, and its buttons use it: "
       },
       {
        "t": "code",
        "v": "kind"
       },
       {
        "t": "text",
        "v": " is "
       },
       {
        "t": "code",
        "v": "page_break"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "column_break"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "divider"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "picture"
       },
       {
        "t": "text",
        "v": " (with "
       },
       {
        "t": "code",
        "v": "picture"
       },
       {
        "t": "text",
        "v": ", an asset from "
       },
       {
        "t": "code",
        "v": "add_image"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "insert_image"
       },
       {
        "t": "text",
        "v": "), "
       },
       {
        "t": "code",
        "v": "table"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "chart"
       },
       {
        "t": "text",
        "v": " (its ID or name), "
       },
       {
        "t": "code",
        "v": "equation"
       },
       {
        "t": "text",
        "v": " (with "
       },
       {
        "t": "code",
        "v": "latex"
       },
       {
        "t": "text",
        "v": "), "
       },
       {
        "t": "code",
        "v": "contents"
       },
       {
        "t": "text",
        "v": " (with "
       },
       {
        "t": "code",
        "v": "list"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "title"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "code",
        "v": "levels"
       },
       {
        "t": "text",
        "v": "), "
       },
       {
        "t": "code",
        "v": "bibliography"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "index"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "sidebar"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "pull_quote"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "key_figure"
       },
       {
        "t": "text",
        "v": " (with "
       },
       {
        "t": "code",
        "v": "text"
       },
       {
        "t": "text",
        "v": "). A field that the kind doesn't take is refused."
       }
      ],
      [
       {
        "t": "code",
        "v": "format_list"
       },
       {
        "t": "text",
        "v": " changes a list's numbers or bullets, and "
       },
       {
        "t": "code",
        "v": "move_list_item"
       },
       {
        "t": "text",
        "v": " moves an item a level in or out."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A cell in braces, by its name or its place, is a live value: "
      },
      {
       "t": "code",
       "v": "\"text\":\"Loans are {TotalLoans} taka.\""
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "code",
       "v": "{Data!C2}"
      },
      {
       "t": "text",
       "v": " keeps showing what the cell has. When an ID, a style or the words aren't there, or the words are there twice, nothing is changed, and the answer says what there is to choose from. Each command is one step for "
      },
      {
       "t": "bold",
       "v": "Undo"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "What a command would do"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Put "
      },
      {
       "t": "code",
       "v": "\"dry_run\": true"
      },
      {
       "t": "text",
       "v": " beside the fields of any command that changes, opens, saves or exports something. The answer says in plain words what it would do, and nothing happens, in the report or outside it:"
      }
     ]
    },
    {
     "t": "pre",
     "v": "{\"cmd\":\"insert\",\"kind\":\"table\",\"table\":\"Loans\",\"after\":\"p-loans\",\"dry_run\":true}"
    },
    {
     "t": "pre",
     "v": "{\"kind\":\"dry_run\",\"would\":[\"Add a table of Loans after the paragraph \\\"The first loan was…\\\" (p-loans).\"],\"note\":\"This was a dry run: nothing was changed or written. Send the same command without dry_run to do it.\"}"
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "It is refused as the command itself would be, with the same message, such as a table that isn't there."
       }
      ],
      [
       {
        "t": "text",
        "v": "For a save or an export it names the file and says whether one is there already. An export is not made, so a fault that only shows while the file is made isn't told ahead."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "When an agent types a figure itself"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid works figures out, an AI model shouldn't. So when a command of an agent or a script puts a figure in the report by hand, such as \"grew 42%\", the command still runs, but its answer begins with a "
      },
      {
       "t": "code",
       "v": "warning"
      },
      {
       "t": "text",
       "v": ". It names the figures and says how to do it instead: put the number or its formula in a Calc cell, and write that cell in the text as a live value."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "No warning"
       },
       {
        "t": "text",
        "v": " for a figure that the file's tables, cells, settings or live charts have, also rounded (12.4% for 0.12418), or that was in the report already."
       }
      ],
      [
       {
        "t": "bold",
        "v": "No warning"
       },
       {
        "t": "text",
        "v": " for ordinary numbers: dates, years, times and periods, numbers of tables, sections and rules, and counts up to ten."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Charts too:"
       },
       {
        "t": "text",
        "v": " "
       },
       {
        "t": "code",
        "v": "chart_save"
       },
       {
        "t": "text",
        "v": " with values that no table has is warned of. So is a number typed over a formula in Calc with "
       },
       {
        "t": "code",
        "v": "calc_set_cell"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "calc_set_cells"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "For you:"
       },
       {
        "t": "text",
        "v": " the list of what agents did, under the shield, notes how many figures a command typed. What you type in the window yourself never gives a warning."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Numbers that an agent puts in Calc cells count as data, so look at those too."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "How an agent pastes, and makes pivot tables"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"paste\",\"under\":\"ID\",\"html\":\"<table>…</table>\"}"
       },
       {
        "t": "text",
        "v": " puts in what was copied from Word, Excel or a web page, as "
       },
       {
        "t": "bold",
        "v": "Ctrl+V"
       },
       {
        "t": "text",
        "v": " does. Tables become Calc tables, and the answer says what was left out. Nothing is fetched from the web."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"add_pivot\",\"from\":\"Loans\",\"rows\":[\"Branch\"],\"values\":[\"Sum of Amount\",\"Count\"],\"totals\":\"grand\"}"
       },
       {
        "t": "text",
        "v": " makes a pivot table by the names of the columns. The app works out the figures. A value is Sum, Average, Count, Distinct count, Min, Max, Median, Standard deviation, Variance, Product, First or Last, \"of\" and a column; First and Last go by the order of the rows in the source."
       }
      ],
      [
       {
        "t": "text",
        "v": "A value can be shown otherwise after \"as\": "
       },
       {
        "t": "code",
        "v": "\"values\":[\"Sum of Amount\",\"Sum of Amount as share of grand total\"]"
       },
       {
        "t": "text",
        "v": ". The others are share of row total, share of column total, share of parent total, difference from Month = Jan, % difference from Month = Jan, rank, rank smallest first and running total in Month (of a Sum or a Count). The app works them out; that is then the value's name, in "
       },
       {
        "t": "code",
        "v": "formats"
       },
       {
        "t": "text",
        "v": " too."
       }
      ],
      [
       {
        "t": "text",
        "v": "In "
       },
       {
        "t": "code",
        "v": "rows"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "code",
        "v": "columns"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "\"Date by month\""
       },
       {
        "t": "text",
        "v": " (or year, quarter, month name, week, day) groups dates, and "
       },
       {
        "t": "code",
        "v": "\"Amount by 100000\""
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "code",
        "v": "\"Amount by 0, 100000, 500000\""
       },
       {
        "t": "text",
        "v": " puts numbers in ranges. "
       },
       {
        "t": "code",
        "v": "\"sort\":[\"Branch by Sum of Amount\"]"
       },
       {
        "t": "text",
        "v": " puts the largest first. "
       },
       {
        "t": "code",
        "v": "\"conditions\":[\"Branch top 10 by Sum of Amount\",\"Branch contains Dhaka\"]"
       },
       {
        "t": "text",
        "v": " keeps only those; totals still count what top, bottom and where leave out. Names of months go by the calendar."
       }
      ],
      [
       {
        "t": "code",
        "v": "\"calculated_fields\":[\"Profit = Sales - Cost\",\"Margin = Profit / Sales\"]"
       },
       {
        "t": "text",
        "v": " with "
       },
       {
        "t": "code",
        "v": "\"values\":[\"Profit\",\"Margin\"]"
       },
       {
        "t": "text",
        "v": " adds fields that the app works out. A column in a formula stands for its sum, so a margin is right in every total too. A formula can use + - * / and brackets, numbers, and ABS, ROUND, FLOOR, CEIL, COALESCE and IF; write a name with signs in it in square brackets."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"change_pivot\",\"pivot\":\"By branch\",\"columns\":[\"Month\"]}"
       },
       {
        "t": "text",
        "v": " changes one; what is left out stays. "
       },
       {
        "t": "code",
        "v": "\"form\":\"compact\""
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "code",
        "v": "\"blank_lines\":true"
       },
       {
        "t": "text",
        "v": " and "
       },
       {
        "t": "code",
        "v": "\"closed\":[\"East\"]"
       },
       {
        "t": "text",
        "v": " change only how the report shows it, so they need no refresh; the table in Calc keeps every row."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"pivot_fields\",\"from\":\"Loans\"}"
       },
       {
        "t": "text",
        "v": " lists the columns to use, and with "
       },
       {
        "t": "code",
        "v": "\"values_of\":\"Branch\""
       },
       {
        "t": "text",
        "v": " the values to filter by."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"pivot_rows\",\"pivot\":\"By branch\",\"row\":[\"Dhaka\"],\"column\":\"Sum of Amount\"}"
       },
       {
        "t": "text",
        "v": " shows the rows behind a figure. "
       },
       {
        "t": "code",
        "v": "row"
       },
       {
        "t": "text",
        "v": " has its labels, the outermost first: fewer of them for a subtotal, none for the grand total. The answer has 100 rows at most unless "
       },
       {
        "t": "code",
        "v": "limit"
       },
       {
        "t": "text",
        "v": " says otherwise (200 at most), and "
       },
       {
        "t": "code",
        "v": "total"
       },
       {
        "t": "text",
        "v": " says how many there are."
       }
      ],
      [
       {
        "t": "code",
        "v": "{\"cmd\":\"data_send_to_calc\",\"pipeline\":\"view2\",\"table\":\"Totals\"}"
       },
       {
        "t": "text",
        "v": ", with the "
       },
       {
        "t": "code",
        "v": "view"
       },
       {
        "t": "text",
        "v": " that "
       },
       {
        "t": "code",
        "v": "add_pivot"
       },
       {
        "t": "text",
        "v": " answered, makes a table of it for the report."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A column that isn't there is refused, with the columns that are."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "What to ask for"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "An agent can do nearly all that the buttons do. For example:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "text",
        "v": "\"Make a cover page with our logo, the title and a blue band across the top.\""
       }
      ],
      [
       {
        "t": "text",
        "v": "\"Make a flyer for our open day from the event template.\""
       }
      ],
      [
       {
        "t": "text",
        "v": "\"Let the text of the left frame go on in the right one.\""
       }
      ],
      [
       {
        "t": "text",
        "v": "\"Put the 42% growth as a key figure beside the first paragraph.\""
       }
      ],
      [
       {
        "t": "text",
        "v": "\"Let the text go around the branch photo, and cut a tenth off its left side.\""
       }
      ]
     ]
    },
    {
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "Check an agent's work as you would a new colleague's, especially numbers and anything that goes outside your organisation."
      }
     ]
    }
   ]
  },
  "security": {
   "title": "How DocuGrid keeps your work safe",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid is built for reports with private numbers. Most of its protection works without you doing anything. This page explains what it does and the few choices that are yours."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Your files stay on your computer"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "DocuGrid never connects to the internet. Reports, data and pictures are not sent anywhere. Links in a report open in your browser only after you click "
      },
      {
       "t": "bold",
       "v": "Open in browser"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Reviews of signed pages are kept in DocuGrid's own folder in your Windows account until you delete them. See "
      },
      {
       "t": "link",
       "v": "Check signed paper copies",
       "to": "sign-back"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The parts that read files run locked down"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The parts of DocuGrid that read data files and draw pages run as separate small programs in a Windows sandbox, with no network and no access to your other files. If a damaged or harmful file tries to do something bad, it is stopped there. If one of them takes too long or uses too much memory, DocuGrid stops it and tells you."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The security list"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Click the lock at the bottom of the left strip (or the "
      },
      {
       "t": "bold",
       "v": "Protected"
      },
      {
       "t": "text",
       "v": " / "
      },
      {
       "t": "bold",
       "v": "Not protected"
      },
      {
       "t": "text",
       "v": " badge in the top bar). The list shows each protection with a mark:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "✓"
       },
       {
        "t": "text",
        "v": " the protection is on."
       }
      ],
      [
       {
        "t": "bold",
        "v": "!"
       },
       {
        "t": "text",
        "v": " it is on, but weaker on this PC. For example, older Windows 10 may refuse the strongest sandbox; DocuGrid then uses a weaker one and says which setting was left out."
       }
      ],
      [
       {
        "t": "bold",
        "v": "✕"
       },
       {
        "t": "text",
        "v": " it is off. Tell your IT team."
       }
      ],
      [
       {
        "t": "bold",
        "v": "–"
       },
       {
        "t": "text",
        "v": " it does not apply, such as "
       },
       {
        "t": "bold",
        "v": "No agent has changed this file"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Reports from other people"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A report can read files from the computer it was made on, or carry saved SQL views. When you open such a report from someone else, a yellow bar says so, and "
      },
      {
       "t": "bold",
       "v": "nothing is read or run until you allow it"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "ol",
     "items": [
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Review"
       },
       {
        "t": "text",
        "v": " on the yellow bar."
       }
      ],
      [
       {
        "t": "text",
        "v": "For each file or SQL view, check that you expected it. A saved SQL view shows the query it runs."
       }
      ],
      [
       {
        "t": "text",
        "v": "Click "
       },
       {
        "t": "bold",
        "v": "Allow"
       },
       {
        "t": "text",
        "v": " for the ones you trust, or "
       },
       {
        "t": "bold",
        "v": "Allow all for this session"
       },
       {
        "t": "text",
        "v": ". Click "
       },
       {
        "t": "bold",
        "v": "Not now"
       },
       {
        "t": "text",
        "v": " to keep them blocked."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Refresh All Data"
      },
      {
       "t": "text",
       "v": " stays off until you have decided."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "What travels inside a report"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A .dgd file carries more than the pages show. Before you give the file itself to someone, think of:"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "SQL queries:"
       },
       {
        "t": "text",
        "v": " the last 100 that were run in the "
       },
       {
        "t": "bold",
        "v": "SQL Editor"
       },
       {
        "t": "text",
        "v": ", with their times. To clear them, open the SQL Editor, click "
       },
       {
        "t": "bold",
        "v": "History"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Clear history"
       },
       {
        "t": "text",
        "v": " and save. See "
       },
       {
        "t": "link",
        "v": "Clean and shape data with steps",
        "to": "data-steps"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Earlier versions,"
       },
       {
        "t": "text",
        "v": " if you keep them. See "
       },
       {
        "t": "link",
        "v": "Open, save and name your reports",
        "to": "files"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "The data"
       },
       {
        "t": "text",
        "v": " behind the tables and charts, also rows that no page shows."
       }
      ]
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "A PDF has none of these."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Locking a report"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "To make a report unreadable without a passphrase, see "
      },
      {
       "t": "link",
       "v": "Lock a report with a passphrase",
       "to": "protect"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "When AI agents use DocuGrid"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If you let an AI agent use DocuGrid, it can only work in the folders you give it, and some things stay for people only. See "
      },
      {
       "t": "link",
       "v": "Let an AI agent use DocuGrid",
       "to": "agents"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    }
   ]
  },
  "problems": {
   "title": "Common problems and what the messages mean",
   "blocks": [
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "This page lists the messages you are most likely to see, what they mean, and what to do. Use the "
      },
      {
       "t": "bold",
       "v": "Search help"
      },
      {
       "t": "text",
       "v": " box with a word from the message to find it quickly."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "\"to fix before export\""
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The top bar shows this with a count when something in the report does not work out. The PDF cannot be made until each one is fixed. Open "
      },
      {
       "t": "bold",
       "v": "Publish"
      },
      {
       "t": "text",
       "v": ": "
      },
      {
       "t": "bold",
       "v": "Before export"
      },
      {
       "t": "text",
       "v": " lists them. Click "
      },
      {
       "t": "bold",
       "v": "Go to the document"
      },
      {
       "t": "text",
       "v": " to fix them."
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Data Pill"
       },
       {
        "t": "text",
        "v": " and a name, such as "
       },
       {
        "t": "italic",
        "v": "Data Pill Capital[Total]"
       },
       {
        "t": "text",
        "v": ": a live value points at a table, cell or name that is no longer there, or no longer holds one value. With "
       },
       {
        "t": "bold",
        "v": "#REF!"
       },
       {
        "t": "text",
        "v": " in it, the row or column of its cell was deleted. "
       },
       {
        "t": "bold",
        "v": "Undo"
       },
       {
        "t": "text",
        "v": " brings it back, or click the shaded value in the text and pick it again. See "
       },
       {
        "t": "link",
        "v": "Put live numbers in your sentences",
        "to": "live-values"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "table"
       },
       {
        "t": "text",
        "v": " and a name: the report shows a Calc table that was deleted or renamed outside DocuGrid. Insert the table again, or delete the block."
       }
      ],
      [
       {
        "t": "bold",
        "v": "chart"
       },
       {
        "t": "text",
        "v": " and a name: the chart was deleted. Delete the block, or make the chart again."
       }
      ],
      [
       {
        "t": "bold",
        "v": "picture"
       },
       {
        "t": "text",
        "v": ": a picture's file is missing from the report. Delete it and insert it again."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Master Page"
       },
       {
        "t": "text",
        "v": " and a name: a section uses a master page that is not in this report. Pick another master page for the section (see "
       },
       {
        "t": "link",
        "v": "Organise with the outline and sections",
        "to": "outline-sections"
       },
       {
        "t": "text",
        "v": ")."
       }
      ],
      [
       {
        "t": "bold",
        "v": "cross-reference"
       },
       {
        "t": "text",
        "v": ": a reference to another part of the report points at a block that was deleted. The pages show "
       },
       {
        "t": "bold",
        "v": "[missing reference]"
       },
       {
        "t": "text",
        "v": " there. Double-click it to pick another."
       }
      ],
      [
       {
        "t": "bold",
        "v": "The first heading … is Heading 2. Make it Heading 1"
       },
       {
        "t": "text",
        "v": ": the report's first heading must be Heading 1. Click in that heading and pick "
       },
       {
        "t": "bold",
        "v": "Heading 1"
       },
       {
        "t": "text",
        "v": " in the style box."
       }
      ],
      [
       {
        "t": "bold",
        "v": "… is Heading 3 straight after a Heading 1. Make it Heading 2"
       },
       {
        "t": "text",
        "v": ": a heading skips a level. Change it as the message says, or add the missing heading above it."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "\"No table called …\""
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "You typed or pasted the name of a table, column, sheet, cell name or font that is not there. The message lists those that are. Nothing was changed: correct the name and try again."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "If it shows when you "
      },
      {
       "t": "bold",
       "v": "paste text from another report"
      },
      {
       "t": "text",
       "v": ", that text has live values or tables which this report does not have. Bring the table over first (see "
      },
      {
       "t": "link",
       "v": "Make tables and put them in the report",
       "to": "calc-tables"
      },
      {
       "t": "text",
       "v": "), or paste as plain text with "
      },
      {
       "t": "code",
       "v": "Ctrl+Shift+V"
      },
      {
       "t": "text",
       "v": "."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "\"Undone: …\""
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "This is not an error. "
      },
      {
       "t": "bold",
       "v": "Undo"
      },
      {
       "t": "text",
       "v": " took back something that you may not see on the page, such as a cell or a chart, and says what. "
      },
      {
       "t": "bold",
       "v": "Redo"
      },
      {
       "t": "text",
       "v": " puts it back."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "When the export stops"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "typesetting took longer than … seconds and was stopped"
       },
       {
        "t": "text",
        "v": ": the report took too long to lay out, so DocuGrid stopped it to keep the computer usable. This happens with very long reports or very large tables. Split the report into sections, or move very long tables to an annex."
       }
      ],
      [
       {
        "t": "bold",
        "v": "equation …"
       },
       {
        "t": "text",
        "v": ": an equation could not be drawn. Click it and fix what the equation box says."
       }
      ],
      [
       {
        "t": "bold",
        "v": "image …"
       },
       {
        "t": "text",
        "v": ": a picture could not be used. Insert it again, saved as PNG or JPEG."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Pictures"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "unsupported image type (only PNG, JPEG and SVG are accepted)"
       },
       {
        "t": "text",
        "v": ": save the picture in one of these types and insert it again."
       }
      ],
      [
       {
        "t": "bold",
        "v": "this picture has too many colours or details to be redrawn as shapes"
       },
       {
        "t": "text",
        "v": ": "
       },
       {
        "t": "bold",
        "v": "Logo as shapes"
       },
       {
        "t": "text",
        "v": " is for simple logos. Use "
       },
       {
        "t": "bold",
        "v": "Image"
       },
       {
        "t": "text",
        "v": " for this one."
       }
      ],
      [
       {
        "t": "bold",
        "v": "image is too large"
       },
       {
        "t": "text",
        "v": ": the file or the picture's size is over DocuGrid's limit. Make it smaller in a photo editor first."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Files"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "This report is protected"
       },
       {
        "t": "text",
        "v": ": type its passphrase. If you have lost it, the report cannot be opened; nobody can get it back."
       }
      ],
      [
       {
        "t": "bold",
        "v": "That did not unlock the file."
       },
       {
        "t": "text",
        "v": ": the passphrase is wrong, or the keyfile is missing. Check "
       },
       {
        "t": "bold",
        "v": "This file also needs its keyfile"
       },
       {
        "t": "text",
        "v": " if it needs one."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Strong enough"
       },
       {
        "t": "text",
        "v": " never appears when protecting: the passphrase is too easy to guess. Click "
       },
       {
        "t": "bold",
        "v": "Generate"
       },
       {
        "t": "text",
        "v": ", or use more words."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Start a new report? Unsaved changes in this one will be lost."
       },
       {
        "t": "text",
        "v": ": click "
       },
       {
        "t": "bold",
        "v": "Cancel"
       },
       {
        "t": "text",
        "v": " and save first, unless you want to throw the changes away."
       }
      ]
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Autosave stopped: the file was changed by something else."
       },
       {
        "t": "text",
        "v": ": another person or program wrote the file. "
       },
       {
        "t": "bold",
        "v": "Save"
       },
       {
        "t": "text",
        "v": " replaces theirs with yours; "
       },
       {
        "t": "bold",
        "v": "Save As"
       },
       {
        "t": "text",
        "v": " keeps both."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Recovered reports"
       },
       {
        "t": "text",
        "v": " opens by itself: DocuGrid closed before some changes were saved. Open the report, check it and save it. See "
       },
       {
        "t": "link",
        "v": "Open, save and name your reports",
        "to": "files"
       },
       {
        "t": "text",
        "v": "."
       }
      ],
      [
       {
        "t": "bold",
        "v": "unsafe or unknown entry …"
       },
       {
        "t": "text",
        "v": ": the report was saved by a newer DocuGrid. Open it with that version or a later one. If the name is "
       },
       {
        "t": "code",
        "v": "sql_history.json"
       },
       {
        "t": "text",
        "v": ", clearing the SQL history there and saving is enough (see "
       },
       {
        "t": "link",
        "v": "How DocuGrid keeps your work safe",
        "to": "security"
       },
       {
        "t": "text",
        "v": ")."
       }
      ],
      [
       {
        "t": "bold",
        "v": "A report holds 200 versions at most."
       },
       {
        "t": "text",
        "v": ": delete some in "
       },
       {
        "t": "bold",
        "v": "File"
       },
       {
        "t": "text",
        "v": " › "
       },
       {
        "t": "bold",
        "v": "Version history"
       },
       {
        "t": "text",
        "v": "."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Data"
      }
     ]
    },
    {
     "t": "ul",
     "items": [
      [
       {
        "t": "bold",
        "v": "Too many rows for a Calc table"
       },
       {
        "t": "text",
        "v": ": a Calc table can hold up to 50,000 rows. Shape the data first, for example with "
       },
       {
        "t": "bold",
        "v": "Group and summarise"
       },
       {
        "t": "text",
        "v": " or "
       },
       {
        "t": "bold",
        "v": "Filter rows"
       },
       {
        "t": "text",
        "v": " (see "
       },
       {
        "t": "link",
        "v": "Clean and shape data with steps",
        "to": "data-steps"
       },
       {
        "t": "text",
        "v": ")."
       }
      ],
      [
       {
        "t": "bold",
        "v": "The yellow bar: This report reads … files from your computer"
       },
       {
        "t": "text",
        "v": ": the report was made on another computer. Click "
       },
       {
        "t": "bold",
        "v": "Review"
       },
       {
        "t": "text",
        "v": " and allow only what you expect (see "
       },
       {
        "t": "link",
        "v": "How DocuGrid keeps your work safe",
        "to": "security"
       },
       {
        "t": "text",
        "v": ")."
       }
      ],
      [
       {
        "t": "bold",
        "v": "Only https:// and mailto: links are allowed."
       },
       {
        "t": "text",
        "v": ": links must be web addresses starting with https:// or email addresses. Other links could open programs on your PC."
       }
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "The security list shows ! or ✕"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "See "
      },
      {
       "t": "link",
       "v": "How DocuGrid keeps your work safe",
       "to": "security"
      },
      {
       "t": "text",
       "v": ". A "
      },
      {
       "t": "bold",
       "v": "!"
      },
      {
       "t": "text",
       "v": " on an older Windows 10 is expected; a "
      },
      {
       "t": "bold",
       "v": "✕"
      },
      {
       "t": "text",
       "v": " is worth telling your IT team about."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Still stuck?"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "Save your report, close DocuGrid and open it again. If the problem stays, note the exact message and what you did just before it, and ask whoever looks after DocuGrid in your organisation."
      }
     ]
    }
   ]
  }
 }
};
