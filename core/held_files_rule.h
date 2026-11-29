#ifndef BROWSER_CORE_HELD_FILES_RULE_H_
#define BROWSER_CORE_HELD_FILES_RULE_H_

namespace browser_core {

// Whether the app hears that the user put files into a file field of a tab's page through the
// page's own Choose File… (bc_host's held_files_chosen, #4520): only for a tab the user |held| from
// an agent as the page's chooser ended, and only when it ended with |any| file. A cancel, or a tab
// nobody holds, tells nothing. Apart from content so browser_core_unittests tests it alone.
bool TellsHeldFilesChosen(bool held, bool any);

}  // namespace browser_core

#endif  // BROWSER_CORE_HELD_FILES_RULE_H_
