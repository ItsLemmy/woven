// The calls the app's Spaces sync reads and changes the live Spaces with. Each change is the one
// Space, Window or Tab call the core's own Spaces sync made before the app owned its rules.

#include <algorithm>
#include <cstring>
#include <deque>
#include <optional>
#include <string>
#include <vector>

#include "base/base64.h"
#include "base/functional/bind.h"
#include "base/logging.h"
#include "base/strings/utf_string_conversions.h"
#include "base/time/time.h"
#include "base/uuid.h"
#include "browser_core/favorites.h"
#include "browser_core/handed.h"
#include "browser_core/profiles.h"
#include "browser_core/public/browser_core.h"
#include "browser_core/session.h"
#include "browser_core/space.h"
#include "browser_core/sync_records.h"
#include "browser_core/tab.h"
#include "browser_core/window.h"
#include "components/sessions/core/serialized_navigation_entry.h"
#include "components/sync/base/unique_position.h"
#include "components/sync/protocol/unique_position.pb.h"
#include "ui/base/idle/idle.h"
#include "ui/base/page_transition_types.h"
#include "url/gurl.h"

namespace {

using browser_core::Space;
using browser_core::Tab;
using browser_core::Window;

constexpr base::TimeDelta kInUse = base::Minutes(10);

const char* Text(const char* text) {
  return text ? text : "";
}

size_t Copy(const std::string& text, char* out, size_t capacity) {
  if (out && capacity) {
    const size_t size = std::min(text.size(), capacity - 1);
    std::memcpy(out, text.data(), size);
    out[size] = '\0';
  }
  return text.size();
}

// Keeps the strings a bc_sync_spaces call passes until it returns.
class Strings {
 public:
  const char* Keep(std::string text) { return kept_.emplace_back(std::move(text)).c_str(); }

  bc_sync_node NodeOf(const Space::Node* node) {
    if (!node || !node->id.is_valid()) {
      return {};
    }
    // As the core's own Spaces sync sent it, an invalid position too.
    std::string position;
    node->position.SerializeToString(&position);
    return {.id = Keep(node->id.AsLowercaseString()),
            .position = Keep(base::Base64Encode(position))};
  }

 private:
  std::deque<std::string> kept_;
};

std::optional<Space::Node> NodeFrom(const bc_sync_node* node) {
  if (!node || !node->id) {
    return std::nullopt;
  }
  Space::Node made{base::Uuid::ParseLowercase(node->id), syncer::UniquePosition()};
  std::string bytes;
  sync_pb::UniquePosition position;
  if (node->position && base::Base64Decode(node->position, &bytes) &&
      position.ParseFromString(bytes)) {
    made.position = syncer::UniquePosition::FromProto(position);
  }
  if (!made.id.is_valid()) {
    return std::nullopt;
  }
  return made;
}

bc_sync_row RowOf(Strings& strings, const Space& space, bc_id row) {
  bc_sync_row each = {
      .row = row,
      .node = strings.NodeOf(space.NodeOf(row)),
      .folder = space.FolderOf(row),
      .is_folder = space.IsFolder(row),
      .is_today_folder = space.IsTodayFolder(row),
  };
  if (each.is_folder) {
    each.name = strings.Keep(space.FolderName(row));
    each.icon = strings.Keep(space.FolderIcon(row));
    return each;
  }
  const bool pinned = std::ranges::contains(space.pinned_rows(), row);
  if (pinned) {
    each.url = strings.Keep(space.PinnedUrl(row).spec());
  }
  Tab* tab = Tab::Get(row);
  if (!tab) {
    return each;
  }
  each.tab = true;
  each.name = strings.Keep(tab->name());
  each.icon = strings.Keep(tab->icon());
  each.title = strings.Keep(tab->Title());
  if (!pinned) {
    each.url = strings.Keep(tab->Url().spec());
  }
  each.showing = Window::Showing(row) != nullptr;
  each.seen = (each.showing ? base::Time::Now() : tab->last_seen()).ToTimeT();
  each.loaded = tab->web_contents() != nullptr;
  return each;
}

browser_core::SavedTab SavedOf(const GURL& url,
                               const char* title,
                               const char* name,
                               const char* icon,
                               ui::PageTransition transition) {
  browser_core::SavedTab saved;
  sessions::SerializedNavigationEntry& page = saved.history.emplace_back();
  page.set_index(0);
  page.set_virtual_url(url);
  page.set_original_request_url(url);
  page.set_title(base::UTF8ToUTF16(Text(title)));
  page.set_transition_type(transition);
  page.set_timestamp(base::Time::Now());
  saved.name = Text(name);
  saved.icon = Text(icon);
  return saved;
}

GURL PageUrlOf(bc_id tab) {
  const Tab* each = Tab::Get(tab);
  return each ? each->Url() : GURL();
}

}

void bc_sync_spaces(void (*take)(void* context,
                                 const bc_sync_space* spaces,
                                 size_t count,
                                 const bc_sync_handed* handed,
                                 size_t handed_count),
                    void* context) {
  if (!take) {
    return;
  }
  Strings strings;
  std::deque<std::vector<bc_sync_row>> rows;
  std::vector<bc_sync_space> spaces;
  for (Space* space : Space::All()) {
    bc_sync_space each = {
        .space = space->id(),
        .node = strings.NodeOf(&space->node()),
        .agent = space->agent().has_value(),
        .name = strings.Keep(space->name()),
        .has_color = space->color().has_value(),
        .color = space->color().value_or(0),
        .icon = strings.Keep(space->icon()),
        .theme = strings.Keep(space->theme()),
        .touched = space->touched(),
        .favorites = browser_core::Favorites::In(*space).size(),
    };
    const auto list = [&](const std::vector<bc_id>& ids, const bc_sync_row** out, size_t* count) {
      std::vector<bc_sync_row>& kept = rows.emplace_back();
      for (bc_id row : ids) {
        kept.push_back(RowOf(strings, *space, row));
      }
      *out = kept.data();
      *count = kept.size();
    };
    list(space->pinned_rows(), &each.pinned, &each.pinned_count);
    list(space->today(), &each.today, &each.today_count);
    list(space->TodayFolders(), &each.today_folders, &each.today_folders_count);
    spaces.push_back(each);
  }
  std::vector<bc_sync_handed> handed;
  for (const auto& [tab, mark] : browser_core::handed::All()) {
    handed.push_back({
        .tab = tab,
        .home = mark.home,
        .pin = mark.pin.has_value(),
        .node = mark.node.id.is_valid() ? strings.Keep(mark.node.id.AsLowercaseString()) : "",
    });
  }
  take(context, spaces.data(), spaces.size(), handed.data(), handed.size());
}

bc_id bc_sync_space_put(bc_id id,
                        const char* name,
                        bool has_color,
                        uint32_t color,
                        const char* icon,
                        const char* theme) {
  Space* space = id ? Space::FromId(id) : nullptr;
  if (id && !space) {
    return 0;
  }
  if (!space) {
    space = Space::Create(Text(name));
    space->SetProfile(browser_core::DirOf(browser_core::StartProfile()));
  }
  space->SetName(Text(name));
  space->SetColor(has_color ? std::optional(color) : std::nullopt);
  space->SetIcon(Text(icon));
  space->SetTheme(Text(theme));
  return space->id();
}

void bc_sync_node_set(bc_id id, bc_id row, const bc_sync_node* node) {
  Space* space = Space::FromId(id);
  const std::optional<Space::Node> made = NodeFrom(node);
  if (!space || !made) {
    return;
  }
  if (!row) {
    space->RestoreNodes(*made, {});
  } else {
    space->RestoreNodes(space->node(), {{row, *made}});
  }
}

void bc_sync_remove(bc_id id, bc_id row) {
  Space* space = Space::FromId(id);
  if (!row) {
    if (space) {
      Window::DeleteSpace(id);
    }
  } else if (space && space->IsFolder(row)) {
    space->DeleteFolder(row);
  } else if (Tab::Get(row)) {
    LOG(ERROR) << "browser: synced close " << row;
    Window::CloseTab(row);
  }
}

void bc_sync_move_to_space(bc_id tab, bc_id space) {
  Window::MoveToSpace(tab, space);
}

bc_id bc_sync_folder_add(bc_id id, const char* name, const char* icon, bc_id folder, size_t at) {
  Space* space = Space::FromId(id);
  if (!space) {
    return 0;
  }
  const bc_id row = space->AddFolder(Text(name), folder, at);
  space->SetFolderIcon(row, Text(icon));
  return row;
}

bc_id bc_sync_today_folder_add(bc_id id,
                               const char* name,
                               const char* icon,
                               const bc_id* tabs,
                               size_t count) {
  Space* space = Space::FromId(id);
  if (!space) {
    return 0;
  }
  const bc_id row =
      space->AddTodayFolder(Text(name), tabs ? std::vector<bc_id>(tabs, tabs + count)
                                             : std::vector<bc_id>());
  if (row) {
    space->SetFolderIcon(row, Text(icon));
  }
  return row;
}

void bc_sync_folder_put(bc_id id, bc_id folder, const char* name, const char* icon) {
  if (Space* space = Space::FromId(id); space && space->IsFolder(folder)) {
    space->RenameFolder(folder, Text(name));
    space->SetFolderIcon(folder, Text(icon));
  }
}

bc_id bc_sync_tab_add(bc_id id,
                      bool pinned,
                      bc_id folder,
                      size_t at,
                      const char* url,
                      const char* title,
                      const char* name,
                      const char* icon,
                      int64_t seen) {
  Space* space = Space::FromId(id);
  if (!space) {
    return 0;
  }
  const GURL page(Text(url));
  browser_core::SavedTab saved =
      SavedOf(page, title, name, icon,
              pinned ? ui::PAGE_TRANSITION_AUTO_BOOKMARK : ui::PAGE_TRANSITION_LINK);
  if (!pinned) {
    saved.last_seen =
        seen < 0 ? base::Time::Now() : std::min(base::Time::FromTimeT(seen), base::Time::Now());
  }
  const bc_id row = Tab::Restore(space->profile(), saved);
  if (!row) {
    return 0;
  }
  if (pinned) {
    space->AddPinned(row, folder, at, page);
  } else if (folder) {
    space->AddAt(row, 0);
    space->Move(row, false, folder, at, [](bc_id) { return GURL(); });
  } else {
    space->AddAt(row, at);
  }
  return row;
}

void bc_sync_move(bc_id id, bc_id row, bool pinned, bc_id folder, size_t at, const char* url) {
  Space* space = Space::FromId(id);
  if (!space) {
    return;
  }
  if (pinned && space->IsTodayFolder(row)) {
    space->MoveFolder(row, true, folder, at, &PageUrlOf);
    return;
  }
  if (!pinned && space->IsFolder(row)) {
    space->MoveFolder(row, false, folder, at, [](bc_id) { return GURL(); });
    return;
  }
  const GURL page(Text(url));
  space->Move(row, pinned, folder, at, [&](bc_id) { return pinned ? page : GURL(); });
}

void bc_sync_pinned_url_set(bc_id id, bc_id tab, const char* url) {
  if (Space* space = Space::FromId(id)) {
    space->SetPinnedUrl(tab, GURL(Text(url)));
  }
}

void bc_sync_repoint(bc_id id, const char* url, const char* title) {
  Tab* tab = Tab::Get(id);
  const GURL page(Text(url));
  if (!tab || !page.is_valid() || page == tab->Url() || Window::Showing(id)) {
    return;
  }
  auto repoint = base::BindOnce(
      [](bc_id row, const GURL& url, const std::u16string& title) {
        if (Tab* tab = Tab::Get(row)) {
          tab->Repoint(url, title);
        }
      },
      id, page, base::UTF8ToUTF16(Text(title)));
  if (tab->web_contents()) {
    tab->Unload(std::move(repoint));
  } else {
    std::move(repoint).Run();
  }
}

void bc_sync_see(bc_id id, int64_t seen) {
  Tab* tab = Tab::Get(id);
  const base::Time at = std::min(base::Time::FromTimeT(seen), base::Time::Now());
  if (tab && at > tab->last_seen()) {
    tab->set_last_seen(at);
  }
}

size_t bc_sync_here(char* guid, size_t capacity) {
  return Copy(browser_core::sync_records::Here(BC_SYNC_RECORDS_SPACES), guid, capacity);
}

bool bc_sync_ours(const char* guid) {
  return guid && *guid && browser_core::sync_records::Ours(BC_SYNC_RECORDS_SPACES, guid);
}

size_t bc_sync_devices(char* guids, size_t capacity) {
  std::string lines;
  for (const std::string& guid : browser_core::sync_records::AccountDevices(BC_SYNC_RECORDS_SPACES)) {
    lines += guid + "\n";
  }
  return Copy(lines, guids, capacity);
}

bool bc_in_use(void) {
  return ui::CalculateIdleTime() < kInUse.InSeconds();
}
