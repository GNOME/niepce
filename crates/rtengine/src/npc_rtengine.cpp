/*
 * niepce - npc_rtengine.cpp
 *
 * Copyright (C) 2023-2026 Hubert Figuière
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

#include <glibmm/ustring.h>
#include <giomm/init.h>
#include "npc_rtconfig.h"
#include "npc_rtengine.h"

extern Glib::ustring argv0;

namespace rtengine {
  void init_() {
    argv0 = DATA_SEARCH_PATH;
    Gio::init();
    auto& app = App::get();
    app.setArgv0(argv0);
  }
}
