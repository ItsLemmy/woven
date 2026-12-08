#ifndef BROWSER_CORE_AGENT_AUTOFILL_H_
#define BROWSER_CORE_AGENT_AUTOFILL_H_

#include <cstdint>
#include <vector>

#include "base/functional/callback_forward.h"
#include "browser_core/public/browser_core.h"

namespace content {
class WebContents;
}

namespace browser_core {

bool IsAgentTab(content::WebContents* contents);

bool RefuseAgentPasskey(content::WebContents* contents, bool asks);

void FillForUser(bc_id tab);

bool SavedLoginFits(content::WebContents* contents);

using SignInFilled = base::OnceCallback<void(std::vector<int64_t> fields)>;
void FillSignIn(content::WebContents* contents, int64_t password_field, SignInFilled filled);

void EmptySignIn(content::WebContents* contents,
                 std::vector<int64_t> fields,
                 base::OnceCallback<void(bool left)> emptied);

}

#endif
