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
    "fonts-languages",
    "outline-sections",
    "inserting",
    "page-preview"
   ]
  },
  {
   "title": "Sharing",
   "pages": [
    "export-pdf"
   ]
  }
 ],
 "context": {
  "document": "typing",
  "publish": "export-pdf"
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
        "v": " export the PDF or a Word copy, and check signed pages."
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
       "v": ": a list of the report's sections, headings and blocks. Click a line in the outline to jump to it. See "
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
       "v": ") go under it. If the first heading is smaller, the PDF cannot be made, because screen readers need the headings in order. You can also pick a heading from the style box on the "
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
     "src": "img/first-export.jpg"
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
     "t": "tip",
     "c": [
      {
       "t": "text",
       "v": "Save often. DocuGrid does not save by itself."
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
        "v": ") takes back your last change. Press it again to go further back."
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
        "v": " to see what it will take back."
       }
      ]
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
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Heading 2"
       },
       {
        "t": "text",
        "v": ", "
       },
       {
        "t": "bold",
        "v": "Heading 3:"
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
       "v": " for Heading 2, or "
      },
      {
       "t": "code",
       "v": "###"
      },
      {
       "t": "text",
       "v": " for Heading 3."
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
      ]
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "Line up a paragraph"
      }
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
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab, pick "
      },
      {
       "t": "bold",
       "v": "Align to start"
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
       "v": "Justify"
      },
      {
       "t": "text",
       "v": ". "
      },
      {
       "t": "italic",
       "v": "Start"
      },
      {
       "t": "text",
       "v": " means left for English, and right for Arabic."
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
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "When you use a font from your PC, DocuGrid saves a copy of the font styles the report uses (such as regular and bold) inside the file. Someone who opens the report on another PC sees the same letters."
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
        "v": "Arabic runs from right to left by itself. If a paragraph starts on the wrong side, click the "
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
        "v": " tab. Each click moves to the next choice: "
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
       "v": ", "
      },
      {
       "t": "bold",
       "v": "H2"
      },
      {
       "t": "text",
       "v": " or "
      },
      {
       "t": "bold",
       "v": "H3"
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
        "v": "Under the picture, type a short description in "
       },
       {
        "t": "bold",
        "v": "Alt text"
       },
       {
        "t": "text",
        "v": ", for example "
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
        "v": "If you want words under the picture in the PDF, type them in "
       },
       {
        "t": "bold",
        "v": "Picture caption"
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
       "v": "A copy of the picture is saved inside the report, so it does not matter if the original file is moved later."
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
        "v": ". A small box opens."
       }
      ],
      [
       {
        "t": "text",
        "v": "Type the equation in LaTeX, for example "
       },
       {
        "t": "code",
        "v": "\\frac{a}{b} \\times 100"
       },
       {
        "t": "text",
        "v": ". The box says "
       },
       {
        "t": "bold",
        "v": "Looks good."
       },
       {
        "t": "text",
        "v": " when it can be drawn, or what is wrong."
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
       "v": " into the report. When the numbers change, the report changes with them."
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
       "v": "Export a PDF",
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
  "export-pdf": {
   "title": "Export a PDF",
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
       "v": "5. Export"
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
     "t": "h3",
     "c": [
      {
       "t": "text",
       "v": "If the export stops with a PDF/UA error"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "PDF/UA is the standard that lets screen readers read the PDF, and DocuGrid will not break it. The most common message is "
      },
      {
       "t": "bold",
       "v": "the first heading must be of level 1"
      },
      {
       "t": "text",
       "v": ": the report's first heading is a Heading 2 or Heading 3. Click in that heading, pick "
      },
      {
       "t": "bold",
       "v": "Heading 1"
      },
      {
       "t": "text",
       "v": " in the style box on the "
      },
      {
       "t": "bold",
       "v": "Home"
      },
      {
       "t": "text",
       "v": " tab, and export again."
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "text",
       "v": "The other common one is "
      },
      {
       "t": "bold",
       "v": "skipped from heading level 1 to 3"
      },
      {
       "t": "text",
       "v": ": a Heading 3 comes straight after a Heading 1. Make it a Heading 2, or add a Heading 2 above it."
      }
     ]
    },
    {
     "t": "h2",
     "c": [
      {
       "t": "text",
       "v": "A Word copy"
      }
     ]
    },
    {
     "t": "p",
     "c": [
      {
       "t": "bold",
       "v": "Export Word copy (.docx)…"
      },
      {
       "t": "text",
       "v": " makes a copy someone can edit in Microsoft Word. Keep the PDF as the official record: the Word copy may look a little different."
      }
     ]
    }
   ]
  }
 }
};
